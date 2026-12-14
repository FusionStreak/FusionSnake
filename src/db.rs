//! `SQLite` database layer (async via `sqlx`).
//!
//! A single `fusion_snake.db` file stores:
//! - **`turns`** — one row per move decision (training features)
//! - **`outcomes`** — one row per completed game (labels for ML)
//! - **`game_stats`** — one aggregate row per engine (replaces the old JSON file)
//!
//! Every row is attributed to the engine that played it, so two of our
//! engines can share a game (same `game_id`) without clobbering each other.
//!
//! All writes are async and use WAL journal mode so they never block
//! the critical move-response path.

use fusion_core::MoveFeatures;
use log::{error, info, warn};
use serde::Deserialize;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Row, SqlitePool};
use std::env;
use std::path::Path;
use std::str::FromStr;

use crate::arena::parse::{GameFacts, GameStatus, Leaderboard, Ratings};
use crate::responses;
use fusion_models::{GameSource, GameType};

/// Format a timestamp for storage as UTC with a `+00:00` offset.
///
/// `recorded_at` columns are sorted as text, so new rows must stay comparable
/// with existing ones.
pub(crate) fn format_timestamp(at: time::OffsetDateTime) -> String {
    let at = at.to_offset(time::UtcOffset::UTC);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:09}+00:00",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second(),
        at.nanosecond()
    )
}

// ---------------------------------------------------------------------------
// Pool initialisation
// ---------------------------------------------------------------------------

/// Create the connection pool and run migrations (idempotent `CREATE TABLE`).
///
/// The DB path defaults to `./data/fusion_snake.db` and can be overridden
/// with the `DATABASE_URL` environment variable.
pub async fn init() -> SqlitePool {
    let url =
        env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite:./data/fusion_snake.db".to_string());

    // Make sure the directory exists before SQLite tries to create the file
    if let Some(path) = url.strip_prefix("sqlite:")
        && let Some(parent) = Path::new(path).parent()
        && let Err(e) = tokio::fs::create_dir_all(parent).await
    {
        error!("Cannot create DB directory {}: {e}", parent.display());
    }

    let opts = SqliteConnectOptions::from_str(&url)
        .expect("Invalid DATABASE_URL")
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(std::time::Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(opts)
        .await
        .expect("Failed to open SQLite database");

    run_migrations(&pool).await;
    migrate_json_stats(&pool).await;
    info!("Database ready: {url}");
    pool
}

/// Create tables if they do not already exist, then apply column migrations.
async fn run_migrations(pool: &SqlitePool) {
    migrate_turns_table(pool).await;
    create_supporting_tables(pool).await;
    migrate_outcomes_source_column(pool).await;
    migrate_outcomes_engine(pool).await;
    migrate_game_stats_engine(pool).await;
    migrate_outcomes_attribution(pool).await;
    migrate_outcomes_duel_game_type(pool).await;
    migrate_outcomes_player_count(pool).await;
    migrate_outcomes_you_id(pool).await;
    create_arena_tables(pool).await;
    migrate_arena_games_retry(pool).await;
    create_params_sets_table(pool).await;
}

const CREATE_PARAMS_SETS: &str = r"
    CREATE TABLE IF NOT EXISTS params_sets (
        engine      TEXT NOT NULL,
        params_hash TEXT NOT NULL,
        params      TEXT NOT NULL,
        first_seen  TEXT NOT NULL,
        last_activated TEXT,
        PRIMARY KEY (engine, params_hash)
    )
";

/// Create the table recording each distinct params set an engine has run.
async fn create_params_sets_table(pool: &SqlitePool) {
    sqlx::query(CREATE_PARAMS_SETS)
        .execute(pool)
        .await
        .expect("Failed to create params_sets table");
    if !has_column(pool, "params_sets", "last_activated").await {
        sqlx::query("ALTER TABLE params_sets ADD COLUMN last_activated TEXT")
            .execute(pool)
            .await
            .expect("Failed to add last_activated column to params_sets");
        info!("Migrated params_sets table: added 'last_activated' column");
    }
    sqlx::query("UPDATE params_sets SET last_activated = first_seen WHERE last_activated IS NULL")
        .execute(pool)
        .await
        .expect("Failed to backfill params_sets.last_activated");
}

/// Add nullable columns recording which params and build played each game.
/// Rows from before this migration keep `NULL`, meaning "not recorded".
async fn migrate_outcomes_attribution(pool: &SqlitePool) {
    if !has_column(pool, "outcomes", "params_hash").await {
        sqlx::query("ALTER TABLE outcomes ADD COLUMN params_hash TEXT")
            .execute(pool)
            .await
            .expect("Failed to add params_hash column to outcomes");
        info!("Migrated outcomes table: added 'params_hash' column");
    }
    if !has_column(pool, "outcomes", "engine_version").await {
        sqlx::query("ALTER TABLE outcomes ADD COLUMN engine_version TEXT")
            .execute(pool)
            .await
            .expect("Failed to add engine_version column to outcomes");
        info!("Migrated outcomes table: added 'engine_version' column");
    }
}

/// Reclassify rows stored as the old `duel` game type. A Duel is a
/// `standard`-ruleset game with two snakes, not a mode of its own.
async fn migrate_outcomes_duel_game_type(pool: &SqlitePool) {
    let updated =
        sqlx::query("UPDATE outcomes SET game_type = 'standard' WHERE game_type = 'duel'")
            .execute(pool)
            .await
            .expect("Failed to reclassify duel outcomes as standard")
            .rows_affected();
    if updated > 0 {
        info!("Migrated outcomes table: reclassified {updated} 'duel' rows as 'standard'");
    }
}

/// Add the nullable `player_count` column and fill it for rows that lack it
/// from the `turns` log: the most snakes seen in any turn of the game is the
/// starting count, since snakes are only ever removed. Rows whose game has no
/// logged turns stay `NULL`.
async fn migrate_outcomes_player_count(pool: &SqlitePool) {
    if !has_column(pool, "outcomes", "player_count").await {
        sqlx::query("ALTER TABLE outcomes ADD COLUMN player_count INTEGER")
            .execute(pool)
            .await
            .expect("Failed to add player_count column to outcomes");
        info!("Migrated outcomes table: added 'player_count' column");
    }
    let updated = sqlx::query(
        r"
        UPDATE outcomes
        SET player_count = (
            SELECT MAX(t.num_snakes) FROM turns t
            WHERE t.engine = outcomes.engine AND t.game_id = outcomes.game_id
        )
        WHERE player_count IS NULL
          AND EXISTS (
            SELECT 1 FROM turns t
            WHERE t.engine = outcomes.engine AND t.game_id = outcomes.game_id
          )
        ",
    )
    .execute(pool)
    .await
    .expect("Failed to backfill outcomes.player_count")
    .rows_affected();
    if updated > 0 {
        info!("Migrated outcomes table: backfilled player_count for {updated} rows");
    }
}

/// Add the nullable `you_id` column: our snake's id in that game, which is how
/// the Arena identifies us. Rows from before this migration keep `NULL`.
async fn migrate_outcomes_you_id(pool: &SqlitePool) {
    if !has_column(pool, "outcomes", "you_id").await {
        sqlx::query("ALTER TABLE outcomes ADD COLUMN you_id TEXT")
            .execute(pool)
            .await
            .expect("Failed to add you_id column to outcomes");
        info!("Migrated outcomes table: added 'you_id' column");
    }
}

const CREATE_ARENA_GAMES: &str = r"
    CREATE TABLE IF NOT EXISTS arena_games (
        engine          TEXT    NOT NULL,
        game_id         TEXT    NOT NULL,
        created_at_us   INTEGER,
        placement       INTEGER,
        death_turn      INTEGER,
        death_cause     TEXT,
        status          TEXT    NOT NULL,
        fetched_at      TEXT    NOT NULL,
        PRIMARY KEY (engine, game_id)
    )
";

const CREATE_ARENA_RATINGS: &str = r"
    CREATE TABLE IF NOT EXISTS arena_ratings (
        engine          TEXT    NOT NULL,
        leaderboard_id  TEXT    NOT NULL,
        season_id       TEXT    NOT NULL,
        created_at_us   INTEGER NOT NULL,
        display_score   REAL    NOT NULL,
        smoothed_score  REAL    NOT NULL,
        PRIMARY KEY (engine, leaderboard_id, created_at_us)
    )
";

const CREATE_ARENA_LEADERBOARDS: &str = r"
    CREATE TABLE IF NOT EXISTS arena_leaderboards (
        leaderboard_id  TEXT    PRIMARY KEY,
        name            TEXT    NOT NULL,
        game_type       TEXT    NOT NULL,
        match_size      INTEGER NOT NULL
    )
";

/// Create the tables holding Arena data about our own snakes.
async fn create_arena_tables(pool: &SqlitePool) {
    for (name, sql) in [
        ("arena_games", CREATE_ARENA_GAMES),
        ("arena_ratings", CREATE_ARENA_RATINGS),
        ("arena_leaderboards", CREATE_ARENA_LEADERBOARDS),
        (
            "idx_arena_games_created",
            "CREATE INDEX IF NOT EXISTS idx_arena_games_created ON arena_games (created_at_us)",
        ),
    ] {
        sqlx::query(sql)
            .execute(pool)
            .await
            .unwrap_or_else(|e| panic!("Failed to create {name}: {e}"));
    }
}

/// Add the retry bookkeeping to `arena_games`: `attempts` (fetches that left the game pending)
/// and `next_attempt_at` (Unix seconds; `NULL` means due now). Existing rows keep `0`/`NULL`.
async fn migrate_arena_games_retry(pool: &SqlitePool) {
    for (column, sql) in [
        (
            "attempts",
            "ALTER TABLE arena_games ADD COLUMN attempts INTEGER NOT NULL DEFAULT 0",
        ),
        (
            "next_attempt_at",
            "ALTER TABLE arena_games ADD COLUMN next_attempt_at INTEGER",
        ),
    ] {
        if !has_column(pool, "arena_games", column).await {
            sqlx::query(sql)
                .execute(pool)
                .await
                .unwrap_or_else(|e| panic!("Failed to add {column} column to arena_games: {e}"));
            info!("Migrated arena_games table: added '{column}' column");
        }
    }
}

/// Whether `table` currently has a column named `column`.
async fn has_column(pool: &SqlitePool, table: &str, column: &str) -> bool {
    sqlx::query_scalar("SELECT COUNT(*) > 0 FROM pragma_table_info(?1) WHERE name = ?2")
        .bind(table)
        .bind(column)
        .fetch_one(pool)
        .await
        .unwrap_or(false)
}

/// Rebuild `table` with `create_sql`, copying rows across with `copy_sql`.
///
/// Used for changes `ALTER TABLE` cannot express (e.g. primary keys). Runs in
/// a single transaction so a failure leaves the original table untouched.
///
/// All arguments are compile-time constants from this module, never user
/// input, which is what makes the dynamic SQL below safe.
async fn rebuild_table(
    pool: &SqlitePool,
    table: &'static str,
    create_sql: &'static str,
    copy_sql: &'static str,
) {
    let old = format!("_{table}_old");
    let mut tx = pool
        .begin()
        .await
        .expect("Failed to begin migration transaction");
    for sql in [
        format!("ALTER TABLE {table} RENAME TO {old}"),
        create_sql.to_string(),
        copy_sql.replace("{old}", &old),
        format!("DROP TABLE {old}"),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(&mut *tx)
            .await
            .unwrap_or_else(|e| panic!("Failed to rebuild {table} table: {e}"));
    }
    tx.commit()
        .await
        .unwrap_or_else(|e| panic!("Failed to commit {table} table rebuild: {e}"));
}

/// Migrate the `turns` table from the legacy schema to the current one, or create it fresh.
async fn migrate_turns_table(pool: &SqlitePool) {
    // If the table has legacy columns (e.g. target_food_distance) from the
    // pre-search era, recreate it.  SQLite lacks DROP COLUMN on older versions,
    // so we rename → create → copy → drop.
    let has_legacy: bool = sqlx::query_scalar(
        "SELECT COUNT(*) > 0 FROM pragma_table_info('turns') WHERE name = 'target_food_distance'",
    )
    .fetch_one(pool)
    .await
    .unwrap_or(false);

    if has_legacy {
        sqlx::query("ALTER TABLE turns RENAME TO _turns_old")
            .execute(pool)
            .await
            .expect("Failed to rename old turns table");
    }

    sqlx::query(
        r"
        CREATE TABLE IF NOT EXISTS turns (
            id                    INTEGER PRIMARY KEY AUTOINCREMENT,
            -- rows predating multi-engine support were all played by 'standard'
            engine                TEXT    NOT NULL DEFAULT 'standard',
            game_id               TEXT    NOT NULL,
            turn                  INTEGER NOT NULL,
            -- snake
            health                INTEGER NOT NULL,
            length                INTEGER NOT NULL,
            head_x                INTEGER NOT NULL,
            head_y                INTEGER NOT NULL,
            -- board
            board_width           INTEGER NOT NULL,
            board_height          INTEGER NOT NULL,
            num_snakes            INTEGER NOT NULL,
            num_food              INTEGER NOT NULL,
            num_hazards           INTEGER NOT NULL,
            hazard_damage_per_turn INTEGER NOT NULL,
            -- competition
            max_enemy_length      INTEGER NOT NULL,
            min_enemy_length      INTEGER NOT NULL,
            length_advantage      INTEGER NOT NULL,
            -- search metadata
            chosen_move           TEXT    NOT NULL,
            search_depth          INTEGER NOT NULL,
            eval_score            INTEGER NOT NULL,
            search_time_ms        INTEGER NOT NULL,
            -- metadata
            recorded_at           TEXT    NOT NULL
        );
        ",
    )
    .execute(pool)
    .await
    .expect("Failed to create turns table");

    if has_legacy {
        // Copy rows that exist in both schemas; new search columns get defaults.
        let _ = sqlx::query(
            r"
            INSERT INTO turns (
                game_id, turn, health, length, head_x, head_y,
                board_width, board_height, num_snakes, num_food, num_hazards,
                hazard_damage_per_turn, max_enemy_length, min_enemy_length,
                length_advantage, chosen_move, search_depth, eval_score,
                search_time_ms, recorded_at
            )
            SELECT
                game_id, turn, health, length, head_x, head_y,
                board_width, board_height, num_snakes, num_food, num_hazards,
                hazard_damage_per_turn, max_enemy_length, min_enemy_length,
                length_advantage, chosen_move, 0, 0,
                0, recorded_at
            FROM _turns_old
            ",
        )
        .execute(pool)
        .await;
        let _ = sqlx::query("DROP TABLE _turns_old").execute(pool).await;
    }

    if !has_column(pool, "turns", "engine").await {
        sqlx::query("ALTER TABLE turns ADD COLUMN engine TEXT NOT NULL DEFAULT 'standard'")
            .execute(pool)
            .await
            .expect("Failed to add engine column to turns");
        info!("Migrated turns table: added 'engine' column");
    }

    // Indexes for the most common query patterns
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_turns_game_id ON turns (game_id);")
        .execute(pool)
        .await
        .expect("Failed to create turns index");
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_turns_engine_game_id ON turns (engine, game_id);")
        .execute(pool)
        .await
        .expect("Failed to create turns engine index");
}

const CREATE_OUTCOMES: &str = r"
    CREATE TABLE IF NOT EXISTS outcomes (
        engine          TEXT    NOT NULL,
        game_id         TEXT    NOT NULL,
        won             INTEGER NOT NULL,
        is_draw         INTEGER NOT NULL,
        total_turns     INTEGER NOT NULL,
        total_food_eaten INTEGER NOT NULL,
        source          TEXT,
        game_type       TEXT,
        max_length_reached INTEGER NOT NULL DEFAULT 0,
        recorded_at     TEXT    NOT NULL,
        PRIMARY KEY (engine, game_id)
    );
";

const CREATE_GAME_STATS: &str = r"
    CREATE TABLE IF NOT EXISTS game_stats (
        engine           TEXT    PRIMARY KEY,
        total_games      INTEGER NOT NULL DEFAULT 0,
        wins             INTEGER NOT NULL DEFAULT 0,
        losses           INTEGER NOT NULL DEFAULT 0,
        draws            INTEGER NOT NULL DEFAULT 0,
        total_turns      INTEGER NOT NULL DEFAULT 0,
        longest_game     INTEGER NOT NULL DEFAULT 0,
        shortest_game    INTEGER NOT NULL DEFAULT 2147483647,
        total_food_eaten INTEGER NOT NULL DEFAULT 0,
        last_played      TEXT
    );
";

/// Create the `outcomes` and `game_stats` tables.
async fn create_supporting_tables(pool: &SqlitePool) {
    sqlx::query(CREATE_OUTCOMES)
        .execute(pool)
        .await
        .expect("Failed to create outcomes table");

    sqlx::query(CREATE_GAME_STATS)
        .execute(pool)
        .await
        .expect("Failed to create game_stats table");
}

/// Re-key `outcomes` by `(engine, game_id)` for databases created before
/// multi-engine support. Existing rows are attributed to `standard`.
async fn migrate_outcomes_engine(pool: &SqlitePool) {
    if has_column(pool, "outcomes", "engine").await {
        return;
    }
    rebuild_table(
        pool,
        "outcomes",
        CREATE_OUTCOMES,
        r"
        INSERT INTO outcomes (
            engine, game_id, won, is_draw, total_turns, total_food_eaten,
            source, game_type, max_length_reached, recorded_at
        )
        SELECT
            'standard', game_id, won, is_draw, total_turns, total_food_eaten,
            source, game_type, max_length_reached, recorded_at
        FROM {old}
        ",
    )
    .await;
    info!("Migrated outcomes table: keyed by (engine, game_id)");
}

/// Convert the legacy single-row `game_stats` table into one row per engine.
/// The existing aggregate is attributed to `standard`.
async fn migrate_game_stats_engine(pool: &SqlitePool) {
    if has_column(pool, "game_stats", "engine").await {
        return;
    }
    rebuild_table(
        pool,
        "game_stats",
        CREATE_GAME_STATS,
        r"
        INSERT INTO game_stats (
            engine, total_games, wins, losses, draws, total_turns,
            longest_game, shortest_game, total_food_eaten, last_played
        )
        SELECT
            'standard', total_games, wins, losses, draws, total_turns,
            longest_game, shortest_game, total_food_eaten, last_played
        FROM {old}
        WHERE total_games > 0
        ",
    )
    .await;
    info!("Migrated game_stats table: one row per engine");
}

/// Add schema columns to `outcomes` for existing databases.
///
/// New databases get them from the `CREATE TABLE IF NOT EXISTS` above, but
/// older databases need `ALTER TABLE` migrations.
async fn migrate_outcomes_source_column(pool: &SqlitePool) {
    let has_source: bool = sqlx::query_scalar(
        "SELECT COUNT(*) > 0 FROM pragma_table_info('outcomes') WHERE name = 'source'",
    )
    .fetch_one(pool)
    .await
    .unwrap_or(false);

    if !has_source {
        sqlx::query("ALTER TABLE outcomes ADD COLUMN source TEXT")
            .execute(pool)
            .await
            .expect("Failed to add source column to outcomes");
        info!("Migrated outcomes table: added 'source' column");
    }

    let has_game_type: bool = sqlx::query_scalar(
        "SELECT COUNT(*) > 0 FROM pragma_table_info('outcomes') WHERE name = 'game_type'",
    )
    .fetch_one(pool)
    .await
    .unwrap_or(false);

    if !has_game_type {
        sqlx::query("ALTER TABLE outcomes ADD COLUMN game_type TEXT")
            .execute(pool)
            .await
            .expect("Failed to add game_type column to outcomes");
        info!("Migrated outcomes table: added 'game_type' column");
    }

    let has_max_length_reached: bool = sqlx::query_scalar(
        "SELECT COUNT(*) > 0 FROM pragma_table_info('outcomes') WHERE name = 'max_length_reached'",
    )
    .fetch_one(pool)
    .await
    .unwrap_or(false);

    if !has_max_length_reached {
        sqlx::query(
            "ALTER TABLE outcomes ADD COLUMN max_length_reached INTEGER NOT NULL DEFAULT 0",
        )
        .execute(pool)
        .await
        .expect("Failed to add max_length_reached column to outcomes");
        info!("Migrated outcomes table: added 'max_length_reached' column");
    }
}

// ---------------------------------------------------------------------------
// One-time migration: JSON stats file → SQLite
// ---------------------------------------------------------------------------

/// Legacy stats structure from the old JSON file (`/data/game_stats.json`).
#[derive(Debug, Deserialize)]
struct LegacyStats {
    total_games: i64,
    wins: i64,
    losses: i64,
    draws: i64,
    total_turns: i64,
    longest_game: i64,
    shortest_game: i64,
    total_food_eaten: i64,
    last_played: Option<String>,
}

/// If the legacy `game_stats.json` file exists **and** the DB row is still at
/// its default (zero games), import the JSON values into `SQLite` and rename the
/// file to `.json.migrated` so the import is never repeated.
async fn migrate_json_stats(pool: &SqlitePool) {
    let json_path = env::var("STATS_FILE").unwrap_or_else(|_| "./data/game_stats.json".to_string());
    let path = Path::new(&json_path);

    if !path.exists() {
        return; // nothing to migrate
    }

    // Only migrate if no games have been recorded yet
    let total: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(total_games), 0) FROM game_stats")
        .fetch_one(pool)
        .await
        .unwrap_or(0);

    if total != 0 {
        info!("game_stats already populated ({total} games) — skipping JSON migration");
        return;
    }

    // Read & parse the legacy file
    let contents = match tokio::fs::read_to_string(path).await {
        Ok(c) => c,
        Err(e) => {
            warn!("Could not read legacy stats file {json_path}: {e}");
            return;
        }
    };

    let legacy: LegacyStats = match serde_json::from_str(&contents) {
        Ok(s) => s,
        Err(e) => {
            warn!("Could not parse legacy stats file {json_path}: {e}");
            return;
        }
    };

    // Write into SQLite
    if let Err(e) = sqlx::query(
        r"
        INSERT OR REPLACE INTO game_stats (
            engine, total_games, wins, losses, draws, total_turns,
            longest_game, shortest_game, total_food_eaten, last_played
        ) VALUES ('standard', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
        ",
    )
    .bind(legacy.total_games)
    .bind(legacy.wins)
    .bind(legacy.losses)
    .bind(legacy.draws)
    .bind(legacy.total_turns)
    .bind(legacy.longest_game)
    .bind(legacy.shortest_game)
    .bind(legacy.total_food_eaten)
    .bind(&legacy.last_played)
    .execute(pool)
    .await
    {
        error!("Failed to migrate legacy stats into SQLite: {e}");
        return;
    }

    // Rename the file so we never import it again
    let migrated = format!("{json_path}.migrated");
    if let Err(e) = tokio::fs::rename(path, &migrated).await {
        warn!("Could not rename legacy stats file to {migrated}: {e}");
    } else {
        info!(
            "Migrated legacy stats from {json_path} → SQLite ({} games, {} wins)",
            legacy.total_games, legacy.wins
        );
    }
}

// ---------------------------------------------------------------------------
// Training data writes
// ---------------------------------------------------------------------------

/// Insert a turn record. Runs async — the caller should `tokio::spawn` this
/// if they want fire-and-forget semantics.
#[allow(clippy::too_many_lines)]
#[allow(clippy::cast_lossless)]
#[allow(clippy::cast_possible_wrap)]
pub async fn insert_turn(pool: &SqlitePool, engine: &str, game_id: &str, f: &MoveFeatures) {
    let recorded_at = format_timestamp(time::OffsetDateTime::now_utc());

    if let Err(e) = sqlx::query(
        r"
        INSERT INTO turns (
            game_id, turn,
            health, length, head_x, head_y,
            board_width, board_height, num_snakes, num_food, num_hazards,
            hazard_damage_per_turn,
            max_enemy_length, min_enemy_length, length_advantage,
            chosen_move, search_depth, eval_score, search_time_ms,
            recorded_at, engine
        ) VALUES (
            ?1, ?2,
            ?3, ?4, ?5, ?6,
            ?7, ?8, ?9, ?10, ?11,
            ?12,
            ?13, ?14, ?15,
            ?16, ?17, ?18, ?19,
            ?20, ?21
        )
        ",
    )
    .bind(game_id)
    .bind(f.turn)
    .bind(i64::from(f.health))
    .bind(i64::from(f.length))
    .bind(i32::from(f.head_x))
    .bind(i32::from(f.head_y))
    .bind(i32::from(f.board_width))
    .bind(i32::from(f.board_height))
    .bind(f.num_snakes as i64)
    .bind(f.num_food as i64)
    .bind(f.num_hazards as i64)
    .bind(f.hazard_damage_per_turn as i64)
    .bind(f.max_enemy_length as i64)
    .bind(f.min_enemy_length as i64)
    .bind(f.length_advantage)
    .bind(f.chosen_move)
    .bind(i32::from(f.search_depth))
    .bind(f.eval_score)
    .bind(f.search_time_ms as i64)
    .bind(&recorded_at)
    .bind(engine)
    .execute(pool)
    .await
    {
        error!("Failed to insert turn: {e}");
    }
}

#[derive(Clone)]
pub struct OutcomeRecord {
    pub won: bool,
    pub is_draw: bool,
    pub total_turns: u32,
    pub total_food_eaten: u32,
    pub source: GameSource,
    pub game_type: GameType,
    pub max_length_reached: u32,
    /// Snakes on the board at the start, if the game was tracked from `/start`.
    pub player_count: Option<u32>,
    /// Hash of the engine params live when the game ended.
    pub params_hash: Option<u64>,
    /// Server version that played the game.
    pub engine_version: Option<&'static str>,
    /// Our snake's id in this game, as the Arena knows it.
    pub you_id: Option<String>,
}

impl OutcomeRecord {
    #[must_use]
    pub fn new(
        won: bool,
        is_draw: bool,
        total_turns: u32,
        total_food_eaten: u32,
        source: GameSource,
        game_type: GameType,
        max_length_reached: u32,
    ) -> Self {
        Self {
            won,
            is_draw,
            total_turns,
            total_food_eaten,
            source,
            game_type,
            max_length_reached,
            player_count: None,
            params_hash: None,
            engine_version: None,
            you_id: None,
        }
    }

    /// Records how many snakes started the game.
    #[must_use]
    pub fn with_player_count(mut self, player_count: Option<u32>) -> Self {
        self.player_count = player_count;
        self
    }

    /// Records our snake's id in this game.
    #[must_use]
    pub fn with_you_id(mut self, id: String) -> Self {
        self.you_id = Some(id);
        self
    }

    /// Records which params and server version played this game.
    #[must_use]
    pub fn attributed_to(mut self, params_hash: Option<u64>, version: &'static str) -> Self {
        self.params_hash = params_hash;
        self.engine_version = Some(version);
        self
    }
}

/// Insert a game outcome row.
pub async fn insert_outcome(
    pool: &SqlitePool,
    engine: &str,
    game_id: &str,
    outcome: OutcomeRecord,
) {
    let recorded_at = format_timestamp(time::OffsetDateTime::now_utc());

    if let Err(e) = sqlx::query(
        r"
        INSERT OR REPLACE INTO outcomes
            (game_id, won, is_draw, total_turns, total_food_eaten, source, game_type, max_length_reached, recorded_at, engine, params_hash, engine_version, player_count, you_id)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
            -- untracked games (e.g. after a restart) fall back to the turns log
            COALESCE(?13, (SELECT MAX(num_snakes) FROM turns WHERE engine = ?10 AND game_id = ?1)),
            ?14)
        ",
    )
    .bind(game_id)
    .bind(outcome.won)
    .bind(outcome.is_draw)
    .bind(i64::from(outcome.total_turns))
    .bind(i64::from(outcome.total_food_eaten))
    .bind(outcome.source.as_str())
    .bind(outcome.game_type.as_str())
    .bind(i64::from(outcome.max_length_reached))
    .bind(&recorded_at)
    .bind(engine)
    .bind(outcome.params_hash.map(format_params_hash))
    .bind(outcome.engine_version)
    .bind(outcome.player_count.map(i64::from))
    .bind(outcome.you_id.as_deref())
    .execute(pool)
    .await
    {
        error!("Failed to insert outcome: {e}");
    }
}

// ---------------------------------------------------------------------------
// Arena enrichment
// ---------------------------------------------------------------------------

/// An Arena game that still needs facts fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingArenaGame {
    pub engine: String,
    pub game_id: String,
    /// Our snake's id in the game, if recorded.
    pub you_id: Option<String>,
    /// `outcomes.recorded_at`: with `engine` and `game_id`, the paging cursor.
    pub recorded_at: String,
}

/// Fetch attempts after which a game that is still pending is marked `failed`.
pub const ARENA_MAX_ATTEMPTS: i64 = 8;
/// Wait before the second attempt, in seconds. Doubles after each further attempt.
const ARENA_RETRY_BASE_SECS: i64 = 5 * 60;
/// Longest wait between attempts, in seconds.
const ARENA_RETRY_MAX_SECS: i64 = 24 * 60 * 60;

/// Formats a query failure. Does not log: callers log once, with their own context.
fn sql_err(what: &str, e: &sqlx::Error) -> String {
    format!("Failed to {what}: {e}")
}

/// Arena outcomes due a fetch, oldest first: those with no `arena_games` row yet, and those
/// still `pending` whose `next_attempt_at` is at or before `now` (Unix seconds).
///
/// Pages by keyset: pass the last game of the previous page as `after`, so games that stay
/// pending without a row (skipped, or whose write failed) cannot block the ones behind them.
pub async fn pending_arena_games(
    pool: &SqlitePool,
    now: i64,
    after: Option<&PendingArenaGame>,
    limit: i64,
) -> Result<Vec<PendingArenaGame>, String> {
    let rows = sqlx::query(
        r"
        SELECT o.engine, o.game_id, o.you_id, o.recorded_at
        FROM outcomes o
        LEFT JOIN arena_games a ON a.engine = o.engine AND a.game_id = o.game_id
        WHERE o.source = ?1
          AND (a.game_id IS NULL OR (a.status = ?2 AND COALESCE(a.next_attempt_at, 0) <= ?3))
          AND (?4 IS NULL OR (o.recorded_at, o.engine, o.game_id) > (?4, ?5, ?6))
        ORDER BY o.recorded_at, o.engine, o.game_id
        LIMIT ?7
        ",
    )
    .bind(GameSource::OfficialArena.as_str())
    .bind(GameStatus::Pending.as_str())
    .bind(now)
    .bind(after.map(|g| g.recorded_at.as_str()))
    .bind(after.map(|g| g.engine.as_str()))
    .bind(after.map(|g| g.game_id.as_str()))
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(|e| sql_err("query pending arena games", &e))?;
    Ok(rows
        .iter()
        .map(|r| PendingArenaGame {
            engine: r.get("engine"),
            game_id: r.get("game_id"),
            you_id: r.get("you_id"),
            recorded_at: r.get("recorded_at"),
        })
        .collect())
}

/// Record a fetch that left the game pending (still running, an HTTP error or an unreadable
/// body). Bumps `attempts` and schedules the next one `5 min * 2^(attempts - 1)` after `now`
/// (Unix seconds), capped at 24 h. The attempt that reaches [`ARENA_MAX_ATTEMPTS`] marks the
/// game `failed` instead, and it is never retried. Returns the new status.
pub async fn record_arena_retry(
    pool: &SqlitePool,
    engine: &str,
    game_id: &str,
    now: i64,
) -> Result<GameStatus, String> {
    let status: String = sqlx::query_scalar(
        r"
        INSERT INTO arena_games (engine, game_id, status, fetched_at, attempts, next_attempt_at)
        VALUES (?1, ?2, CASE WHEN 1 >= ?5 THEN ?7 ELSE ?6 END, ?3, 1, ?4 + ?8)
        ON CONFLICT (engine, game_id) DO UPDATE SET
            attempts = arena_games.attempts + 1,
            status = CASE WHEN arena_games.attempts + 1 >= ?5 THEN ?7 ELSE ?6 END,
            next_attempt_at = ?4 + MIN(?9, ?8 << MIN(arena_games.attempts, 30)),
            fetched_at = excluded.fetched_at
        RETURNING status
        ",
    )
    .bind(engine)
    .bind(game_id)
    .bind(format_timestamp(time::OffsetDateTime::now_utc()))
    .bind(now)
    .bind(ARENA_MAX_ATTEMPTS)
    .bind(GameStatus::Pending.as_str())
    .bind(GameStatus::Failed.as_str())
    .bind(ARENA_RETRY_BASE_SECS)
    .bind(ARENA_RETRY_MAX_SECS)
    .fetch_one(pool)
    .await
    .map_err(|e| sql_err("record arena retry", &e))?;
    GameStatus::from_db(&status).ok_or_else(|| format!("unknown arena game status '{status}'"))
}

/// Store the facts fetched for one Arena game.
pub async fn upsert_arena_game(
    pool: &SqlitePool,
    engine: &str,
    game_id: &str,
    facts: &GameFacts,
) -> Result<(), String> {
    sqlx::query(
        r"
        INSERT INTO arena_games
            (engine, game_id, created_at_us, placement, death_turn, death_cause, status, fetched_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
        ON CONFLICT (engine, game_id) DO UPDATE SET
            created_at_us = excluded.created_at_us,
            placement = excluded.placement,
            death_turn = excluded.death_turn,
            death_cause = excluded.death_cause,
            status = excluded.status,
            fetched_at = excluded.fetched_at
        ",
    )
    .bind(engine)
    .bind(game_id)
    .bind(facts.created_at_us)
    .bind(facts.placement.map(i64::from))
    .bind(facts.death_turn.map(i64::from))
    .bind(facts.death_cause.as_deref())
    .bind(facts.status.as_str())
    .bind(format_timestamp(time::OffsetDateTime::now_utc()))
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(|e| sql_err("upsert arena game", &e))
}

/// Record that the Arena has no such game, so it is not retried.
pub async fn mark_arena_game_missing(
    pool: &SqlitePool,
    engine: &str,
    game_id: &str,
) -> Result<(), String> {
    sqlx::query(
        r"
        INSERT INTO arena_games
            (engine, game_id, created_at_us, placement, death_turn, death_cause, status, fetched_at)
        VALUES (?1, ?2, NULL, NULL, NULL, NULL, ?4, ?3)
        ON CONFLICT (engine, game_id) DO UPDATE SET
            created_at_us = NULL,
            placement = NULL,
            death_turn = NULL,
            death_cause = NULL,
            status = excluded.status,
            fetched_at = excluded.fetched_at
        ",
    )
    .bind(engine)
    .bind(game_id)
    .bind(format_timestamp(time::OffsetDateTime::now_utc()))
    .bind(GameStatus::Missing.as_str())
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(|e| sql_err("mark arena game missing", &e))
}

/// Store a snake's rating history. Returns the number of rows written.
pub async fn upsert_ratings(
    pool: &SqlitePool,
    engine: &str,
    ratings: &Ratings,
) -> Result<u64, String> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| sql_err("begin ratings transaction", &e))?;
    let mut written = 0;
    for p in &ratings.points {
        written += sqlx::query(
            r"
            INSERT INTO arena_ratings
                (engine, leaderboard_id, season_id, created_at_us, display_score, smoothed_score)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT (engine, leaderboard_id, created_at_us) DO UPDATE SET
                season_id = excluded.season_id,
                display_score = excluded.display_score,
                smoothed_score = excluded.smoothed_score
            ",
        )
        .bind(engine)
        .bind(&ratings.leaderboard_id)
        .bind(&ratings.season_id)
        .bind(p.created_at_us)
        .bind(p.display_score)
        .bind(p.smoothed_score)
        .execute(&mut *tx)
        .await
        .map_err(|e| sql_err("upsert arena rating", &e))?
        .rows_affected();
    }
    tx.commit()
        .await
        .map_err(|e| sql_err("commit ratings transaction", &e))?;
    Ok(written)
}

/// Store leaderboard metadata.
pub async fn upsert_leaderboards(pool: &SqlitePool, lbs: &[Leaderboard]) -> Result<(), String> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| sql_err("begin leaderboards transaction", &e))?;
    for lb in lbs {
        sqlx::query(
            r"
            INSERT INTO arena_leaderboards (leaderboard_id, name, game_type, match_size)
            VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT (leaderboard_id) DO UPDATE SET
                name = excluded.name,
                game_type = excluded.game_type,
                match_size = excluded.match_size
            ",
        )
        .bind(&lb.id)
        .bind(&lb.name)
        .bind(lb.game_type.as_str())
        .bind(i64::from(lb.match_size))
        .execute(&mut *tx)
        .await
        .map_err(|e| sql_err("upsert arena leaderboard", &e))?;
    }
    tx.commit()
        .await
        .map_err(|e| sql_err("commit leaderboards transaction", &e))
}

/// Override `placement` from the leaderboard entry. Only existing `arena_games` rows change.
pub async fn set_arena_placements(
    pool: &SqlitePool,
    engine: &str,
    placements: &[(String, u32)],
) -> Result<(), String> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| sql_err("begin placements transaction", &e))?;
    for (game_id, placement) in placements {
        sqlx::query("UPDATE arena_games SET placement = ?3 WHERE engine = ?1 AND game_id = ?2")
            .bind(engine)
            .bind(game_id)
            .bind(i64::from(*placement))
            .execute(&mut *tx)
            .await
            .map_err(|e| sql_err("set arena placement", &e))?;
    }
    tx.commit()
        .await
        .map_err(|e| sql_err("commit placements transaction", &e))
}

// ---------------------------------------------------------------------------
// Params history
// ---------------------------------------------------------------------------

/// Text form of a params hash, as stored in `outcomes` and `params_sets`.
#[must_use]
pub fn format_params_hash(hash: u64) -> String {
    format!("{hash:016x}")
}

/// Record that `engine` is now running the params identified by `params_hash`.
///
/// A new hash gets a row; a known hash keeps its `first_seen` and only has
/// `last_activated` bumped, so history stays ordered by activation. Errors are logged.
pub async fn insert_params_set(
    pool: &SqlitePool,
    engine: &str,
    params_hash: &str,
    params_json: &str,
) {
    upsert_params_set(
        pool,
        engine,
        params_hash,
        params_json,
        &format_timestamp(time::OffsetDateTime::now_utc()),
    )
    .await;
}

/// Like [`insert_params_set`], but for server startup: if `params_hash` is already
/// the most recently activated set, nothing changes, so restarts don't reorder history.
pub async fn record_startup_params_set(
    pool: &SqlitePool,
    engine: &str,
    params_hash: &str,
    params_json: &str,
) {
    match sqlx::query_scalar::<_, String>(
        "SELECT params_hash FROM params_sets WHERE engine = ?1 ORDER BY last_activated DESC LIMIT 1",
    )
    .bind(engine)
    .fetch_optional(pool)
    .await
    {
        Ok(Some(latest)) if latest == params_hash => {}
        Ok(_) => insert_params_set(pool, engine, params_hash, params_json).await,
        Err(e) => error!("Failed to query latest params set: {e}"),
    }
}

async fn upsert_params_set(
    pool: &SqlitePool,
    engine: &str,
    params_hash: &str,
    params_json: &str,
    at: &str,
) {
    if let Err(e) = sqlx::query(
        r"
        INSERT INTO params_sets (engine, params_hash, params, first_seen, last_activated)
        VALUES (?1, ?2, ?3, ?4, ?4)
        ON CONFLICT(engine, params_hash) DO UPDATE SET last_activated = excluded.last_activated
        ",
    )
    .bind(engine)
    .bind(params_hash)
    .bind(params_json)
    .bind(at)
    .execute(pool)
    .await
    {
        error!("Failed to insert params set: {e}");
    }
}

/// Every params set `engine` has run, most recently activated first.
pub async fn get_params_sets(
    pool: &SqlitePool,
    engine: &str,
) -> Result<responses::ParamsHistoryResponse, String> {
    match sqlx::query(
        "SELECT params_hash, params, first_seen, COALESCE(last_activated, first_seen) AS last_activated FROM params_sets WHERE engine = ?1 ORDER BY COALESCE(last_activated, first_seen) DESC",
    )
    .bind(engine)
    .fetch_all(pool)
    .await
    {
        Ok(rows) => {
            let data: Vec<responses::ParamsSetRecord> = rows
                .iter()
                .map(|r| responses::ParamsSetRecord {
                    params_hash: r.get("params_hash"),
                    params: serde_json::from_str(&r.get::<String, _>("params"))
                        .unwrap_or(serde_json::Value::Null),
                    first_seen: r.get("first_seen"),
                    last_activated: r.get("last_activated"),
                })
                .collect();
            let count = data.len();
            Ok(responses::ParamsHistoryResponse { data, count })
        }
        Err(e) => {
            error!("Failed to query params sets: {e}");
            Err("Failed to query params history".to_string())
        }
    }
}

// ---------------------------------------------------------------------------
// Aggregate game stats
// ---------------------------------------------------------------------------

/// Atomically update `engine`'s `game_stats` row after a game ends,
/// creating it on the engine's first game.
pub async fn record_game(
    pool: &SqlitePool,
    engine: &str,
    turns: u32,
    food_eaten: u32,
    won: bool,
    is_draw: bool,
) {
    let now = format_timestamp(time::OffsetDateTime::now_utc());

    let win_inc: i64 = i64::from(won && !is_draw);
    let loss_inc: i64 = i64::from(!won && !is_draw);
    let draw_inc: i64 = i64::from(is_draw);

    if let Err(e) = sqlx::query(
        r"
        INSERT INTO game_stats (
            engine, total_games, wins, losses, draws, total_turns,
            total_food_eaten, longest_game, shortest_game, last_played
        ) VALUES (?7, 1, ?1, ?2, ?3, ?4, ?5, ?4, ?4, ?6)
        ON CONFLICT (engine) DO UPDATE SET
            total_games      = total_games + 1,
            wins             = wins + excluded.wins,
            losses           = losses + excluded.losses,
            draws            = draws + excluded.draws,
            total_turns      = total_turns + excluded.total_turns,
            total_food_eaten = total_food_eaten + excluded.total_food_eaten,
            longest_game     = MAX(longest_game, excluded.longest_game),
            shortest_game    = MIN(shortest_game, excluded.shortest_game),
            last_played      = excluded.last_played
        ",
    )
    .bind(win_inc)
    .bind(loss_inc)
    .bind(draw_inc)
    .bind(i64::from(turns))
    .bind(i64::from(food_eaten))
    .bind(&now)
    .bind(engine)
    .execute(pool)
    .await
    {
        error!("Failed to update game_stats: {e}");
    }
}

// ---------------------------------------------------------------------------
// Query helpers (for API endpoints)
// ---------------------------------------------------------------------------

/// Fetch aggregate stats for one engine, or summed across all engines.
#[allow(clippy::cast_precision_loss)]
pub async fn get_stats(
    pool: &SqlitePool,
    engine: Option<&str>,
) -> Result<responses::StatsResponse, String> {
    match sqlx::query(
        r"
        SELECT
            COALESCE(SUM(total_games), 0)       AS total_games,
            COALESCE(SUM(wins), 0)              AS wins,
            COALESCE(SUM(losses), 0)            AS losses,
            COALESCE(SUM(draws), 0)             AS draws,
            COALESCE(SUM(total_turns), 0)       AS total_turns,
            COALESCE(MAX(longest_game), 0)      AS longest_game,
            COALESCE(MIN(shortest_game), 2147483647) AS shortest_game,
            COALESCE(SUM(total_food_eaten), 0)  AS total_food_eaten,
            MAX(last_played)                    AS last_played
        FROM game_stats
        WHERE ?1 IS NULL OR engine = ?1
        ",
    )
    .bind(engine)
    .fetch_one(pool)
    .await
    {
        Ok(row) => {
            let total_games: i64 = row.get("total_games");
            let wins: i64 = row.get("wins");
            let losses: i64 = row.get("losses");
            let draws: i64 = row.get("draws");
            let total_turns: i64 = row.get("total_turns");
            let longest_game: i64 = row.get("longest_game");
            let shortest_game: i64 = row.get("shortest_game");
            let total_food_eaten: i64 = row.get("total_food_eaten");
            let last_played: Option<String> = row.get("last_played");

            let win_rate = if total_games > 0 {
                wins as f64 / total_games as f64 * 100.0
            } else {
                0.0
            };
            let avg_turns = if total_games > 0 {
                total_turns as f64 / total_games as f64
            } else {
                0.0
            };
            let avg_food = if total_games > 0 {
                total_food_eaten as f64 / total_games as f64
            } else {
                0.0
            };

            Ok(responses::StatsResponse {
                total_games,
                wins,
                losses,
                draws,
                win_rate: format!("{win_rate:.1}"),
                total_turns,
                average_turns: format!("{avg_turns:.1}"),
                longest_game,
                shortest_game: if shortest_game == i64::from(i32::MAX) {
                    0
                } else {
                    shortest_game
                },
                total_food_eaten,
                average_food_eaten: format!("{avg_food:.1}"),
                last_played,
            })
        }
        Err(e) => {
            error!("Failed to fetch game_stats: {e}");
            Err("Failed to fetch stats".to_string())
        }
    }
}

/// Paginated turn records, optionally filtered by `engine` and/or `game_id`.
pub async fn get_turns(
    pool: &SqlitePool,
    engine: Option<&str>,
    game_id: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<responses::PaginatedTurns, String> {
    let result = sqlx::query(
        r"
        SELECT * FROM turns
        WHERE (?1 IS NULL OR engine = ?1) AND (?2 IS NULL OR game_id = ?2)
        ORDER BY id DESC LIMIT ?3 OFFSET ?4
        ",
    )
    .bind(engine)
    .bind(game_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await;

    match result {
        Ok(rows) => {
            let records: Vec<responses::TurnRecord> = rows
                .iter()
                .map(|r| responses::TurnRecord {
                    id: r.get("id"),
                    engine: r.get("engine"),
                    game_id: r.get("game_id"),
                    turn: r.get("turn"),
                    health: r.get("health"),
                    length: r.get("length"),
                    head_x: r.get("head_x"),
                    head_y: r.get("head_y"),
                    board_width: r.get("board_width"),
                    board_height: r.get("board_height"),
                    num_snakes: r.get("num_snakes"),
                    num_food: r.get("num_food"),
                    num_hazards: r.get("num_hazards"),
                    hazard_damage_per_turn: r.get("hazard_damage_per_turn"),
                    max_enemy_length: r.get("max_enemy_length"),
                    min_enemy_length: r.get("min_enemy_length"),
                    length_advantage: r.get("length_advantage"),
                    chosen_move: r.get("chosen_move"),
                    search_depth: r.get("search_depth"),
                    eval_score: r.get("eval_score"),
                    search_time_ms: r.get("search_time_ms"),
                    recorded_at: r.get("recorded_at"),
                })
                .collect();
            let count = records.len();
            Ok(responses::PaginatedTurns {
                data: records,
                count,
            })
        }
        Err(e) => {
            error!("Failed to query turns: {e}");
            Err("Failed to query turns".to_string())
        }
    }
}

/// `WITH` clause defining `rated`: `arena_ratings` plus `delta`, the change
/// from the previous point on the same leaderboard and season.
///
/// A macro rather than a `const` so `concat!` keeps each query a literal.
macro_rules! with_rated {
    () => {
        r"
        WITH rated AS (
          SELECT r.*, r.display_score - LAG(r.display_score) OVER (
                   PARTITION BY r.engine, r.leaderboard_id, r.season_id ORDER BY r.created_at_us) AS delta
          FROM arena_ratings r)
        "
    };
}

/// Joins `outcomes o` to its Arena facts `ag` and rating point `rated`.
macro_rules! outcomes_with_arena {
    () => {
        r"
        FROM outcomes o
        LEFT JOIN arena_games ag ON ag.engine = o.engine AND ag.game_id = o.game_id
        LEFT JOIN rated ON rated.engine = o.engine AND rated.created_at_us = ag.created_at_us
        "
    };
}

/// Paginated game outcomes, optionally filtered by `engine`.
pub async fn get_outcomes(
    pool: &SqlitePool,
    engine: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<responses::PaginatedOutcomes, String> {
    match sqlx::query(concat!(
        with_rated!(),
        r"
        SELECT o.*, ag.placement, ag.death_turn, ag.death_cause,
               rated.display_score AS rating_after, rated.delta AS rating_delta
        ",
        outcomes_with_arena!(),
        r"
        WHERE ?1 IS NULL OR o.engine = ?1
        ORDER BY o.recorded_at DESC LIMIT ?2 OFFSET ?3
        ",
    ))
    .bind(engine)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await
    {
        Ok(rows) => {
            let records: Vec<responses::OutcomeRecord> = rows
                .iter()
                .map(|r| responses::OutcomeRecord {
                    engine: r.get("engine"),
                    game_id: r.get("game_id"),
                    won: r.get("won"),
                    is_draw: r.get("is_draw"),
                    total_turns: r.get("total_turns"),
                    total_food_eaten: r.get("total_food_eaten"),
                    source: r
                        .try_get::<Option<String>, _>("source")
                        .unwrap_or(None)
                        .into(),
                    game_type: r
                        .try_get::<Option<String>, _>("game_type")
                        .unwrap_or(None)
                        .into(),
                    player_count: r.try_get("player_count").unwrap_or(None),
                    max_length_reached: r.try_get("max_length_reached").unwrap_or(0),
                    params_hash: r.try_get("params_hash").unwrap_or(None),
                    engine_version: r.try_get("engine_version").unwrap_or(None),
                    placement: r.get("placement"),
                    death_turn: r.get("death_turn"),
                    death_cause: r.get("death_cause"),
                    rating_after: r.get("rating_after"),
                    rating_delta: r.get("rating_delta"),
                    recorded_at: r.get("recorded_at"),
                })
                .collect();
            let count = records.len();
            Ok(responses::PaginatedOutcomes {
                data: records,
                count,
            })
        }
        Err(e) => {
            error!("Failed to query outcomes: {e}");
            Err("Failed to query outcomes".to_string())
        }
    }
}

/// Convert an aggregated SQL row into a [`responses::TrainingAverages`] struct.
///
/// Uses `try_get` with defaults so that `NULL` values from empty tables
/// are gracefully handled instead of panicking.
fn row_to_averages(row: &sqlx::sqlite::SqliteRow) -> responses::TrainingAverages {
    responses::TrainingAverages {
        total_turns: row.try_get("total_turns").unwrap_or(0),
        avg_health: row.try_get("avg_health").unwrap_or(0.0),
        avg_length: row.try_get("avg_length").unwrap_or(0.0),
        avg_search_depth: row.try_get("avg_search_depth").unwrap_or(0.0),
        avg_eval_score: row.try_get("avg_eval_score").unwrap_or(0.0),
        avg_search_time_ms: row.try_get("avg_search_time_ms").unwrap_or(0.0),
        avg_length_advantage: row.try_get("avg_length_advantage").unwrap_or(0.0),
    }
}

/// Aggregate summary useful for dashboards and quick ML feature analysis:
/// average scores per direction, win-correlated averages, etc.
#[allow(clippy::cast_precision_loss, clippy::too_many_lines)]
pub async fn get_training_summary(
    pool: &SqlitePool,
    engine: Option<&str>,
) -> responses::TrainingSummary {
    // Overall averages across all turns
    let overall = sqlx::query(
        r"
        SELECT
            COUNT(*)                    AS total_turns,
            COUNT(DISTINCT game_id)     AS total_games,
            AVG(health)                 AS avg_health,
            AVG(length)                 AS avg_length,
            AVG(search_depth)           AS avg_search_depth,
            AVG(eval_score)             AS avg_eval_score,
            AVG(search_time_ms)         AS avg_search_time_ms,
            AVG(length_advantage)       AS avg_length_advantage
        FROM turns
        WHERE ?1 IS NULL OR engine = ?1
        ",
    )
    .bind(engine)
    .fetch_one(pool)
    .await;

    // Averages for turns in games that were won
    let won_avg = sqlx::query(
        r"
        SELECT
            COUNT(*)                    AS total_turns,
            AVG(t.health)               AS avg_health,
            AVG(t.length)               AS avg_length,
            AVG(t.search_depth)         AS avg_search_depth,
            AVG(t.eval_score)           AS avg_eval_score,
            AVG(t.search_time_ms)       AS avg_search_time_ms,
            AVG(t.length_advantage)     AS avg_length_advantage
        FROM turns t
        JOIN outcomes o ON t.engine = o.engine AND t.game_id = o.game_id
        WHERE o.won = 1 AND (?1 IS NULL OR t.engine = ?1)
        ",
    )
    .bind(engine)
    .fetch_one(pool)
    .await;

    // Averages for turns in games that were lost
    let lost_avg = sqlx::query(
        r"
        SELECT
            COUNT(*)                    AS total_turns,
            AVG(t.health)               AS avg_health,
            AVG(t.length)               AS avg_length,
            AVG(t.search_depth)         AS avg_search_depth,
            AVG(t.eval_score)           AS avg_eval_score,
            AVG(t.search_time_ms)       AS avg_search_time_ms,
            AVG(t.length_advantage)     AS avg_length_advantage
        FROM turns t
        JOIN outcomes o ON t.engine = o.engine AND t.game_id = o.game_id
        WHERE o.won = 0 AND o.is_draw = 0 AND (?1 IS NULL OR t.engine = ?1)
        ",
    )
    .bind(engine)
    .fetch_one(pool)
    .await;

    let mut summary = responses::TrainingSummary {
        total_games: 0,
        total_turns: 0,
        overall: None,
        won_games: None,
        lost_games: None,
    };

    match overall {
        Ok(ref row) => {
            summary.total_games = row.try_get("total_games").unwrap_or(0);
            summary.total_turns = row.try_get("total_turns").unwrap_or(0);
            summary.overall = Some(row_to_averages(row));
        }
        Err(e) => {
            error!("training summary (overall) failed: {e}");
        }
    }

    match won_avg {
        Ok(ref row) => summary.won_games = Some(row_to_averages(row)),
        Err(e) => {
            error!("training summary (won) failed: {e}");
        }
    }

    match lost_avg {
        Ok(ref row) => summary.lost_games = Some(row_to_averages(row)),
        Err(e) => {
            error!("training summary (lost) failed: {e}");
        }
    }

    summary
}

/// Optional filters shared by the outcome-based stats queries.
#[derive(Default, Clone, Copy)]
pub struct OutcomeFilter<'a> {
    pub engine: Option<&'a str>,
    /// A `GameSource::as_str()` value.
    pub source: Option<&'a str>,
    /// A `GameType::as_str()` value.
    pub game_type: Option<&'a str>,
    /// Snakes at the start of the game. Rows without a recorded count never match.
    pub player_count: Option<u32>,
    /// A `format_params_hash()` value. Rows without a recorded hash never match.
    pub params_hash: Option<&'a str>,
}

/// RFC 3339 form of an Arena `created_at_us` timestamp.
fn format_arena_time(created_at_us: i64) -> Result<String, String> {
    time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(created_at_us) * 1000)
        .map(format_timestamp)
        .map_err(|e| format!("Bad Arena timestamp {created_at_us}: {e}"))
}

/// Per-(engine, params hash[, version]) win/loss comparison.
///
/// Rows with a NULL `params_hash` (legacy data) group together as one
/// "unknown" row. With `merge_versions` the engine version is ignored and
/// reported as `None`.
// `i64` counts to `f64` for a percentage; precision loss only past 2^53 games.
#[allow(clippy::cast_precision_loss)]
pub async fn get_params_comparison(
    pool: &SqlitePool,
    filter: &OutcomeFilter<'_>,
    merge_versions: bool,
) -> Result<responses::ParamsComparisonResponse, String> {
    match sqlx::query(concat!(
        with_rated!(),
        r"
        SELECT o.engine, o.params_hash,
               CASE WHEN ?4 THEN NULL ELSE o.engine_version END AS version_key,
               COUNT(*) AS games,
               COALESCE(SUM(o.won), 0) AS wins,
               COALESCE(SUM(CASE WHEN o.won = 0 AND o.is_draw = 0 THEN 1 ELSE 0 END), 0) AS losses,
               COALESCE(SUM(o.is_draw), 0) AS draws,
               COALESCE(AVG(o.total_turns), 0.0) AS avg_turns,
               COALESCE(AVG(o.max_length_reached), 0.0) AS avg_max_length,
               AVG(ag.placement) AS avg_placement,
               AVG(rated.delta) AS avg_rating_delta,
               MIN(o.recorded_at) AS first_played,
               MAX(o.recorded_at) AS last_played
        ",
        outcomes_with_arena!(),
        r"
        WHERE (?1 IS NULL OR o.engine = ?1)
          AND (?2 IS NULL OR COALESCE(o.source, 'unknown') = ?2)
          AND (?3 IS NULL OR COALESCE(o.game_type, 'unknown') = ?3)
          AND (?5 IS NULL OR o.player_count = ?5)
          AND (?6 IS NULL OR o.params_hash = ?6)
        GROUP BY o.engine, o.params_hash, version_key
        ORDER BY last_played DESC
        ",
    ))
    .bind(filter.engine)
    .bind(filter.source)
    .bind(filter.game_type)
    .bind(merge_versions)
    .bind(filter.player_count)
    .bind(filter.params_hash)
    .fetch_all(pool)
    .await
    {
        Ok(rows) => {
            let data: Vec<responses::ParamsComparisonRow> = rows
                .iter()
                .map(|r| {
                    let games: i64 = r.get("games");
                    let wins: i64 = r.get("wins");
                    let win_rate = if games > 0 {
                        wins as f64 / games as f64 * 100.0
                    } else {
                        0.0
                    };
                    responses::ParamsComparisonRow {
                        engine: r.get("engine"),
                        params_hash: r.get("params_hash"),
                        engine_version: r.get("version_key"),
                        games,
                        wins,
                        losses: r.get("losses"),
                        draws: r.get("draws"),
                        win_rate,
                        avg_turns: r.get("avg_turns"),
                        avg_max_length: r.get("avg_max_length"),
                        avg_placement: r.get("avg_placement"),
                        avg_rating_delta: r.get("avg_rating_delta"),
                        first_played: r.get("first_played"),
                        last_played: r.get("last_played"),
                    }
                })
                .collect();
            let count = data.len();
            Ok(responses::ParamsComparisonResponse { data, count })
        }
        Err(e) => {
            error!("Failed to query params comparison: {e}");
            Err("Failed to query params comparison".to_string())
        }
    }
}

/// Recent per-game stats for win-rate-over-time visualisation.
// `i64` counts to `f64` for a percentage; precision loss only past 2^53 games.
#[allow(clippy::cast_precision_loss)]
pub async fn get_stats_history(
    pool: &SqlitePool,
    filter: &OutcomeFilter<'_>,
    limit: i64,
) -> Result<responses::PaginatedStatsHistory, String> {
    match sqlx::query(concat!(
        with_rated!(),
        r"
        SELECT
            o.engine,
            o.game_id,
            o.won,
            o.is_draw,
            o.total_turns,
            o.total_food_eaten,
            o.source,
            o.game_type,
            o.max_length_reached,
            o.player_count,
            o.recorded_at,
            o.params_hash,
            o.engine_version,
            ag.placement, ag.death_turn, ag.death_cause,
            rated.display_score AS rating_after, rated.delta AS rating_delta,
            -- running aggregates
            SUM(o.won) OVER (ORDER BY o.recorded_at ROWS UNBOUNDED PRECEDING) AS cumulative_wins,
            COUNT(*)   OVER (ORDER BY o.recorded_at ROWS UNBOUNDED PRECEDING) AS cumulative_games
        ",
        outcomes_with_arena!(),
        r"
        WHERE (?1 IS NULL OR o.engine = ?1)
          AND (?2 IS NULL OR COALESCE(o.source, 'unknown') = ?2)
          AND (?3 IS NULL OR COALESCE(o.game_type, 'unknown') = ?3)
          AND (?5 IS NULL OR o.player_count = ?5)
          AND (?6 IS NULL OR o.params_hash = ?6)
        ORDER BY o.recorded_at DESC
        LIMIT ?4
        ",
    ))
    .bind(filter.engine)
    .bind(filter.source)
    .bind(filter.game_type)
    .bind(limit)
    .bind(filter.player_count)
    .bind(filter.params_hash)
    .fetch_all(pool)
    .await
    {
        Ok(rows) => {
            let records: Vec<responses::StatsHistoryRecord> = rows
                .iter()
                .map(|r| {
                    let cum_wins: i64 = r.get("cumulative_wins");
                    let cum_games: i64 = r.get("cumulative_games");
                    let win_rate = if cum_games > 0 {
                        cum_wins as f64 / cum_games as f64 * 100.0
                    } else {
                        0.0
                    };
                    responses::StatsHistoryRecord {
                        engine: r.get("engine"),
                        game_id: r.get("game_id"),
                        won: r.get("won"),
                        is_draw: r.get("is_draw"),
                        total_turns: r.get("total_turns"),
                        total_food_eaten: r.get("total_food_eaten"),
                        source: r
                            .try_get::<Option<String>, _>("source")
                            .unwrap_or(None)
                            .into(),
                        game_type: r
                            .try_get::<Option<String>, _>("game_type")
                            .unwrap_or(None)
                            .into(),
                        player_count: r.try_get("player_count").unwrap_or(None),
                        max_length_reached: r.try_get("max_length_reached").unwrap_or(0),
                        recorded_at: r.get("recorded_at"),
                        params_hash: r.try_get("params_hash").unwrap_or(None),
                        engine_version: r.try_get("engine_version").unwrap_or(None),
                        placement: r.get("placement"),
                        death_turn: r.get("death_turn"),
                        death_cause: r.get("death_cause"),
                        rating_after: r.get("rating_after"),
                        rating_delta: r.get("rating_delta"),
                        cumulative_wins: cum_wins,
                        cumulative_games: cum_games,
                        cumulative_win_rate: format!("{win_rate:.1}"),
                    }
                })
                .collect();
            let count = records.len();
            Ok(responses::PaginatedStatsHistory {
                data: records,
                count,
            })
        }
        Err(e) => {
            error!("Failed to query stats history: {e}");
            Err("Failed to query stats history".to_string())
        }
    }
}

/// How our snakes fare in complete Arena games where we were found in the final frame
/// (`placement` set). A game is survived when it records neither a death cause nor a death turn.
pub async fn get_death_stats(
    pool: &SqlitePool,
    filter: &OutcomeFilter<'_>,
) -> Result<responses::DeathStats, String> {
    // Rows are `(kind, key, count)`: one `total` row, then one per cause and per bucket.
    let rows = sqlx::query(
        r"
        WITH d AS (
          SELECT ag.death_turn, ag.death_cause
          FROM outcomes o
          JOIN arena_games ag ON ag.engine = o.engine AND ag.game_id = o.game_id
          WHERE ag.status = ?6
            AND ag.placement IS NOT NULL
            AND (?1 IS NULL OR o.engine = ?1)
            AND (?2 IS NULL OR COALESCE(o.source, 'unknown') = ?2)
            AND (?3 IS NULL OR COALESCE(o.game_type, 'unknown') = ?3)
            AND (?4 IS NULL OR o.player_count = ?4)
            AND (?5 IS NULL OR o.params_hash = ?5))
        SELECT 'games' AS kind, NULL AS cause, NULL AS start, COUNT(*) AS n FROM d
        UNION ALL
        SELECT 'survived', NULL, NULL, COUNT(*) FROM d
          WHERE death_cause IS NULL AND death_turn IS NULL
        UNION ALL
        SELECT 'cause', death_cause, NULL, COUNT(*) FROM d
          WHERE death_cause IS NOT NULL GROUP BY death_cause
        UNION ALL
        SELECT 'bucket', NULL, death_turn / 25 * 25, COUNT(*) FROM d
          WHERE death_turn IS NOT NULL GROUP BY death_turn / 25 * 25
        ",
    )
    .bind(filter.engine)
    .bind(filter.source)
    .bind(filter.game_type)
    .bind(filter.player_count)
    .bind(filter.params_hash)
    .bind(GameStatus::Complete.as_str())
    .fetch_all(pool)
    .await
    .map_err(|e| sql_err("query death stats", &e))?;

    let mut stats = responses::DeathStats {
        games: 0,
        survived: 0,
        causes: Vec::new(),
        turn_buckets: Vec::new(),
    };
    for r in &rows {
        let n: i64 = r.get("n");
        match r.get::<&str, _>("kind") {
            "games" => stats.games = n,
            "survived" => stats.survived = n,
            "cause" => stats.causes.push(responses::DeathCauseCount {
                cause: r.get("cause"),
                count: n,
            }),
            _ => stats.turn_buckets.push(responses::TurnBucket {
                start: r.get("start"),
                count: n,
            }),
        }
    }
    stats
        .causes
        .sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.cause.cmp(&b.cause)));
    stats.turn_buckets.sort_by_key(|b| b.start);
    Ok(stats)
}

/// Arena rating history per (engine, leaderboard), each oldest first.
///
/// `game_type` and `player_count` filter on the leaderboard. Ratings only
/// exist for Arena games, so any other `source` gives no series. Points whose
/// leaderboard metadata has not been fetched yet are left out.
pub async fn get_rating_series(
    pool: &SqlitePool,
    filter: &OutcomeFilter<'_>,
) -> Result<responses::RatingSeriesResponse, String> {
    if filter
        .source
        .is_some_and(|s| s != GameSource::OfficialArena.as_str())
    {
        return Ok(responses::RatingSeriesResponse { series: Vec::new() });
    }
    let rows = sqlx::query(concat!(
        with_rated!(),
        r"
        SELECT rated.engine, rated.leaderboard_id, lb.name, lb.game_type, lb.match_size,
               rated.created_at_us, rated.season_id, rated.display_score, rated.smoothed_score,
               rated.delta, o.game_id, o.params_hash
        FROM rated
        JOIN arena_leaderboards lb ON lb.leaderboard_id = rated.leaderboard_id
        LEFT JOIN arena_games ag
          ON ag.engine = rated.engine AND ag.created_at_us = rated.created_at_us
        LEFT JOIN outcomes o ON o.engine = ag.engine AND o.game_id = ag.game_id
        WHERE (?1 IS NULL OR rated.engine = ?1)
          AND (?2 IS NULL OR lb.game_type = ?2)
          AND (?3 IS NULL OR lb.match_size = ?3)
          AND (?4 IS NULL OR o.params_hash = ?4)
        ORDER BY rated.engine, rated.leaderboard_id, rated.created_at_us
        ",
    ))
    .bind(filter.engine)
    .bind(filter.game_type)
    .bind(filter.player_count)
    .bind(filter.params_hash)
    .fetch_all(pool)
    .await
    .map_err(|e| sql_err("query rating series", &e))?;

    let mut series: Vec<responses::RatingSeries> = Vec::new();
    for r in &rows {
        let engine: String = r.get("engine");
        let leaderboard_id: String = r.get("leaderboard_id");
        let point = responses::RatingPointRecord {
            at: format_arena_time(r.get("created_at_us"))?,
            season_id: r.get("season_id"),
            rating: r.get("display_score"),
            smoothed: r.get("smoothed_score"),
            delta: r.get("delta"),
            game_id: r.get("game_id"),
            params_hash: r.get("params_hash"),
        };
        match series.last_mut() {
            Some(s) if s.engine == engine && s.leaderboard_id == leaderboard_id => {
                s.points.push(point);
            }
            _ => series.push(responses::RatingSeries {
                engine,
                leaderboard_id,
                name: r.get("name"),
                game_type: Some(r.get::<String, _>("game_type")).into(),
                players: r.get("match_size"),
                points: vec![point],
            }),
        }
    }
    Ok(responses::RatingSeriesResponse { series })
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn memory_pool() -> SqlitePool {
        SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("in-memory database")
    }

    fn at(nanos: i128) -> time::OffsetDateTime {
        time::OffsetDateTime::from_unix_timestamp_nanos(nanos).expect("valid timestamp")
    }

    #[test]
    fn timestamp_keeps_the_stored_utc_format() {
        assert_eq!(
            format_timestamp(at(1_795_284_132_123_456_789)),
            "2026-11-21T18:02:12.123456789+00:00"
        );
    }

    #[test]
    fn timestamp_converts_other_offsets_to_utc() {
        let offset = time::UtcOffset::from_hms(-5, 0, 0).expect("valid offset");
        assert_eq!(
            format_timestamp(at(1_795_284_132_000_000_001).to_offset(offset)),
            "2026-11-21T18:02:12.000000001+00:00"
        );
    }

    #[test]
    fn timestamp_sorts_after_earlier_rows_in_the_old_format() {
        let new = format_timestamp(at(1_795_284_132_123_456_789));
        for old in [
            "2026-11-21T18:02:12+00:00",
            "2026-11-21T18:02:12.123+00:00",
            "2026-11-21T18:02:12.123456+00:00",
        ] {
            assert!(old < new.as_str(), "{old} should sort before {new}");
        }
    }

    fn outcome() -> OutcomeRecord {
        OutcomeRecord::new(
            true,
            false,
            120,
            6,
            GameSource::Unknown,
            GameType::Unknown,
            9,
        )
    }

    #[actix_web::test]
    async fn arena_tables_migration_is_idempotent() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        run_migrations(&pool).await;
        for t in ["arena_games", "arena_ratings", "arena_leaderboards"] {
            let n: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
            )
            .bind(t)
            .fetch_one(&pool)
            .await
            .unwrap();
            assert_eq!(n, 1, "{t}");
        }
        assert!(has_column(&pool, "outcomes", "you_id").await);
    }

    #[actix_web::test]
    async fn outcome_records_you_id() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        insert_outcome(
            &pool,
            "standard",
            "g1",
            outcome().with_you_id("d72a-snake".into()),
        )
        .await;
        insert_outcome(&pool, "standard", "g2", outcome()).await;
        let id: Option<String> =
            sqlx::query_scalar("SELECT you_id FROM outcomes WHERE game_id = 'g1'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(id.as_deref(), Some("d72a-snake"));
        let none: Option<String> =
            sqlx::query_scalar("SELECT you_id FROM outcomes WHERE game_id = 'g2'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(none, None);
    }

    #[actix_web::test]
    async fn attribution_migration_keeps_rows_and_is_idempotent() {
        let pool = memory_pool().await;
        sqlx::query(CREATE_OUTCOMES).execute(&pool).await.unwrap();
        sqlx::query(
            "INSERT INTO outcomes (engine, game_id, won, is_draw, total_turns, \
             total_food_eaten, recorded_at) VALUES ('standard', 'old', 1, 0, 50, 2, 'then')",
        )
        .execute(&pool)
        .await
        .unwrap();

        migrate_outcomes_attribution(&pool).await;
        migrate_outcomes_attribution(&pool).await;
        // `get_outcomes` joins the Arena tables.
        create_arena_tables(&pool).await;

        let rows = get_outcomes(&pool, Some("standard"), 10, 0).await.unwrap();
        assert_eq!(rows.count, 1);
        assert_eq!(rows.data[0].game_id, "old");
        assert_eq!(rows.data[0].total_turns, 50);
        assert_eq!(rows.data[0].params_hash, None);
        assert_eq!(rows.data[0].engine_version, None);
    }

    #[actix_web::test]
    async fn outcome_stores_params_hash_and_version() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;

        let record = outcome().attributed_to(Some(0xabc), "1.2.3");
        insert_outcome(&pool, "standard", "game", record).await;

        let rows = get_outcomes(&pool, Some("standard"), 10, 0).await.unwrap();
        assert_eq!(
            rows.data[0].params_hash.as_deref(),
            Some("0000000000000abc")
        );
        assert_eq!(rows.data[0].engine_version.as_deref(), Some("1.2.3"));
    }

    #[actix_web::test]
    async fn params_sets_record_first_sighting_once() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        insert_params_set(&pool, "standard", "00000000000000aa", r#"{"w":1}"#).await;
        insert_params_set(&pool, "standard", "00000000000000aa", r#"{"w":1}"#).await;
        insert_params_set(&pool, "standard", "00000000000000bb", r#"{"w":2}"#).await;
        let history = get_params_sets(&pool, "standard").await.unwrap();
        assert_eq!(history.count, 2);
        assert_eq!(history.data[0].params_hash, "00000000000000bb"); // most recently activated first
        assert_eq!(history.data[1].params, serde_json::json!({"w": 1}));
    }

    async fn force_params_set(pool: &SqlitePool, hash: &str, at: &str) {
        upsert_params_set(pool, "standard", hash, "{}", at).await;
    }

    #[actix_web::test]
    async fn reactivating_a_params_set_moves_it_to_the_front() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        force_params_set(&pool, "a", "2026-01-01T00:00:00.000000000+00:00").await;
        force_params_set(&pool, "b", "2026-01-02T00:00:00.000000000+00:00").await;
        force_params_set(&pool, "a", "2026-01-03T00:00:00.000000000+00:00").await;
        let h = get_params_sets(&pool, "standard").await.unwrap();
        let order: Vec<&str> = h.data.iter().map(|r| r.params_hash.as_str()).collect();
        assert_eq!(order, ["a", "b"]);
        assert_eq!(h.data[0].first_seen, "2026-01-01T00:00:00.000000000+00:00");
        assert_eq!(
            h.data[0].last_activated,
            "2026-01-03T00:00:00.000000000+00:00"
        );
    }

    #[actix_web::test]
    async fn startup_rerecording_current_hash_does_not_reorder() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        force_params_set(&pool, "a", "2026-01-01T00:00:00.000000000+00:00").await;
        force_params_set(&pool, "b", "2026-01-02T00:00:00.000000000+00:00").await;
        record_startup_params_set(&pool, "standard", "b", "{}").await;
        let h = get_params_sets(&pool, "standard").await.unwrap();
        assert_eq!(h.data[0].params_hash, "b");
        assert_eq!(
            h.data[0].last_activated,
            "2026-01-02T00:00:00.000000000+00:00"
        );
        // A different hash at startup does become the newest.
        record_startup_params_set(&pool, "standard", "a", "{}").await;
        let h = get_params_sets(&pool, "standard").await.unwrap();
        assert_eq!(h.data[0].params_hash, "a");
    }

    #[actix_web::test]
    async fn last_activated_migration_backfills_and_is_idempotent() {
        let pool = memory_pool().await;
        sqlx::query(
            "CREATE TABLE params_sets (engine TEXT NOT NULL, params_hash TEXT NOT NULL, params TEXT NOT NULL, first_seen TEXT NOT NULL, PRIMARY KEY (engine, params_hash))",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO params_sets VALUES ('standard', 'a', '{}', 'T1')")
            .execute(&pool)
            .await
            .unwrap();
        run_migrations(&pool).await;
        run_migrations(&pool).await;
        let h = get_params_sets(&pool, "standard").await.unwrap();
        assert_eq!(h.count, 1);
        assert_eq!(h.data[0].last_activated, "T1");
    }

    #[actix_web::test]
    async fn unknown_filter_matches_legacy_null_source_and_game_type() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        sqlx::query(
            "INSERT INTO outcomes (engine, game_id, won, is_draw, total_turns, total_food_eaten, source, game_type, max_length_reached, recorded_at)
             VALUES ('standard', 'old', 1, 0, 10, 1, NULL, NULL, 3, 'T1')",
        )
        .execute(&pool)
        .await
        .unwrap();
        let filter = OutcomeFilter {
            engine: None,
            source: Some("unknown"),
            game_type: Some("unknown"),
            ..Default::default()
        };
        let cmp = get_params_comparison(&pool, &filter, false).await.unwrap();
        assert_eq!(cmp.count, 1);
        assert_eq!(cmp.data[0].games, 1);
        let hist = get_stats_history(&pool, &filter, 10).await.unwrap();
        assert_eq!(hist.data.len(), 1);
    }

    #[actix_web::test]
    async fn migration_reclassifies_duel_rows_as_standard() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        sqlx::query(
            "INSERT INTO outcomes (engine, game_id, won, is_draw, total_turns, total_food_eaten, source, game_type, max_length_reached, recorded_at)
             VALUES ('standard', 'old', 1, 0, 10, 1, 'custom', 'duel', 3, 'T1')",
        )
        .execute(&pool)
        .await
        .unwrap();
        run_migrations(&pool).await;
        let game_type: String =
            sqlx::query_scalar("SELECT game_type FROM outcomes WHERE game_id = 'old'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(game_type, "standard");
    }

    async fn insert_turn_row(pool: &SqlitePool, game_id: &str, turn: i64, num_snakes: i64) {
        sqlx::query(
            "INSERT INTO turns (engine, game_id, turn, health, length, head_x, head_y, board_width, board_height,
                num_snakes, num_food, num_hazards, hazard_damage_per_turn, max_enemy_length, min_enemy_length,
                length_advantage, chosen_move, search_depth, eval_score, search_time_ms, recorded_at)
             VALUES ('standard', ?1, ?2, 100, 3, 0, 0, 11, 11, ?3, 0, 0, 0, 3, 3, 0, 'up', 1, 0, 1, 'T')",
        )
        .bind(game_id)
        .bind(turn)
        .bind(num_snakes)
        .execute(pool)
        .await
        .unwrap();
    }

    async fn player_count_of(pool: &SqlitePool, game_id: &str) -> Option<i64> {
        sqlx::query_scalar("SELECT player_count FROM outcomes WHERE game_id = ?1")
            .bind(game_id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    #[actix_web::test]
    async fn migration_backfills_player_count_from_turns() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        sqlx::query(
            "INSERT INTO outcomes (engine, game_id, won, is_draw, total_turns, total_food_eaten, source, game_type, max_length_reached, recorded_at)
             VALUES ('standard', 'old', 1, 0, 10, 1, 'custom', 'standard', 3, 'T1'),
                    ('standard', 'no-turns', 1, 0, 10, 1, 'custom', 'standard', 3, 'T2')",
        )
        .execute(&pool)
        .await
        .unwrap();
        insert_turn_row(&pool, "old", 0, 4).await;
        insert_turn_row(&pool, "old", 50, 2).await;
        run_migrations(&pool).await;
        assert_eq!(player_count_of(&pool, "old").await, Some(4));
        assert_eq!(player_count_of(&pool, "no-turns").await, None);
    }

    #[actix_web::test]
    async fn untracked_outcome_takes_player_count_from_turns() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        insert_turn_row(&pool, "g1", 0, 2).await;
        let record = OutcomeRecord::new(
            true,
            false,
            10,
            1,
            GameSource::Custom,
            GameType::Standard,
            3,
        );
        insert_outcome(&pool, "standard", "g1", record.clone()).await;
        assert_eq!(player_count_of(&pool, "g1").await, Some(2));

        let record = record.with_player_count(Some(4));
        insert_outcome(&pool, "standard", "g2", record).await;
        assert_eq!(player_count_of(&pool, "g2").await, Some(4));
    }

    #[actix_web::test]
    async fn filters_by_player_count() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        let base = OutcomeRecord::new(
            true,
            false,
            10,
            1,
            GameSource::Custom,
            GameType::Standard,
            3,
        );
        insert_outcome(
            &pool,
            "standard",
            "duel",
            base.clone().with_player_count(Some(2)),
        )
        .await;
        insert_outcome(
            &pool,
            "standard",
            "four",
            base.clone().with_player_count(Some(4)),
        )
        .await;
        insert_outcome(&pool, "standard", "legacy", base).await;

        let f = OutcomeFilter {
            player_count: Some(2),
            ..Default::default()
        };
        let hist = get_stats_history(&pool, &f, 10).await.unwrap();
        assert_eq!(hist.count, 1);
        assert_eq!(hist.data[0].game_id, "duel");
        assert_eq!(hist.data[0].player_count, Some(2));
        assert_eq!(
            get_params_comparison(&pool, &f, true).await.unwrap().data[0].games,
            1
        );
        let all = get_stats_history(&pool, &OutcomeFilter::default(), 10)
            .await
            .unwrap();
        assert_eq!(all.count, 3);
    }

    #[actix_web::test]
    async fn history_for_unknown_engine_is_empty() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        assert_eq!(get_params_sets(&pool, "nope").await.unwrap().count, 0);
    }

    #[test]
    fn params_hash_is_zero_padded_hex() {
        assert_eq!(format_params_hash(0xabc), "0000000000000abc");
    }

    #[actix_web::test]
    async fn params_sets_migration_is_idempotent() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        run_migrations(&pool).await;
    }

    #[allow(clippy::too_many_arguments)] // test helper, mirrors the outcome columns
    async fn seed(
        pool: &SqlitePool,
        engine: &str,
        game_id: &str,
        won: bool,
        source: GameSource,
        game_type: GameType,
        hash: Option<u64>,
        version: &'static str,
    ) {
        let record = OutcomeRecord::new(won, false, 100, 5, source, game_type, 7)
            .attributed_to(hash, version);
        insert_outcome(pool, engine, game_id, record).await;
    }

    #[actix_web::test]
    async fn comparison_on_empty_db_is_empty() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        let rows = get_params_comparison(&pool, &OutcomeFilter::default(), false)
            .await
            .unwrap();
        assert_eq!(rows.count, 0);
    }

    #[actix_web::test]
    async fn comparison_splits_by_version_unless_merged() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        let (s, t) = (GameSource::OfficialArena, GameType::Solo);
        seed(&pool, "standard", "g1", true, s, t, Some(0xa), "1.0.0").await;
        seed(&pool, "standard", "g2", false, s, t, Some(0xa), "1.0.0").await;
        seed(&pool, "standard", "g3", true, s, t, Some(0xa), "1.1.0").await;

        let split = get_params_comparison(&pool, &OutcomeFilter::default(), false)
            .await
            .unwrap();
        assert_eq!(split.count, 2);
        let merged = get_params_comparison(&pool, &OutcomeFilter::default(), true)
            .await
            .unwrap();
        assert_eq!(merged.count, 1);
        assert_eq!(merged.data[0].games, 3);
        assert_eq!(merged.data[0].wins, 2);
        assert_eq!(merged.data[0].losses, 1);
        assert!((merged.data[0].win_rate - 66.666).abs() < 0.01);
        assert_eq!(merged.data[0].engine_version, None);
    }

    #[actix_web::test]
    async fn comparison_filters_by_source_and_game_type() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        let h = Some(0xa);
        seed(
            &pool,
            "standard",
            "g1",
            true,
            GameSource::OfficialArena,
            GameType::Solo,
            h,
            "1",
        )
        .await;
        seed(
            &pool,
            "standard",
            "g2",
            true,
            GameSource::Custom,
            GameType::Standard,
            h,
            "1",
        )
        .await;

        let f = OutcomeFilter {
            source: Some("official_arena"),
            ..Default::default()
        };
        assert_eq!(
            get_params_comparison(&pool, &f, true).await.unwrap().data[0].games,
            1
        );
        let f = OutcomeFilter {
            game_type: Some("standard"),
            ..Default::default()
        };
        assert_eq!(
            get_params_comparison(&pool, &f, true).await.unwrap().data[0].games,
            1
        );
    }

    #[actix_web::test]
    async fn comparison_groups_null_hash_as_unknown() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        let (s, t) = (GameSource::Custom, GameType::Solo);
        seed(&pool, "standard", "g1", true, s, t, None, "1").await;
        seed(&pool, "standard", "g2", false, s, t, None, "1").await;
        let rows = get_params_comparison(&pool, &OutcomeFilter::default(), true)
            .await
            .unwrap();
        assert_eq!(rows.count, 1);
        assert_eq!(rows.data[0].params_hash, None);
        assert_eq!(rows.data[0].games, 2);
    }

    #[actix_web::test]
    async fn history_cumulative_counts_only_filtered_rows() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        let t = GameType::Solo;
        seed(
            &pool,
            "standard",
            "g1",
            true,
            GameSource::Custom,
            t,
            Some(0xa),
            "1",
        )
        .await;
        seed(
            &pool,
            "standard",
            "g2",
            true,
            GameSource::Custom,
            t,
            Some(0xa),
            "1",
        )
        .await;
        seed(
            &pool,
            "standard",
            "g3",
            true,
            GameSource::OfficialArena,
            t,
            Some(0xa),
            "1",
        )
        .await;
        let f = OutcomeFilter {
            source: Some("official_arena"),
            ..Default::default()
        };
        let h = get_stats_history(&pool, &f, 100).await.unwrap();
        assert_eq!(h.count, 1);
        assert_eq!(h.data[0].cumulative_games, 1);
        assert_eq!(h.data[0].params_hash.as_deref(), Some("000000000000000a"));
    }

    async fn seed_outcome(
        pool: &SqlitePool,
        game_id: &str,
        source: GameSource,
        you_id: Option<&str>,
    ) {
        let mut o = OutcomeRecord::new(true, false, 10, 1, source, GameType::Standard, 3);
        o.you_id = you_id.map(str::to_owned);
        insert_outcome(pool, "standard", game_id, o).await;
    }

    fn facts(
        status: crate::arena::parse::GameStatus,
        placement: Option<u32>,
    ) -> crate::arena::parse::GameFacts {
        crate::arena::parse::GameFacts {
            status,
            created_at_us: Some(1_700_000_000_000_000),
            placement,
            death_turn: Some(40),
            death_cause: Some("collision".into()),
        }
    }

    /// "Now" for retry tests, in Unix seconds.
    const NOW: i64 = 1_800_000_000;

    async fn pending_ids_at(pool: &SqlitePool, now: i64) -> Vec<String> {
        pending_arena_games(pool, now, None, 100)
            .await
            .unwrap()
            .into_iter()
            .map(|g| g.game_id)
            .collect()
    }

    async fn pending_ids(pool: &SqlitePool) -> Vec<String> {
        pending_arena_games(pool, NOW, None, 100)
            .await
            .unwrap()
            .into_iter()
            .map(|g| g.game_id)
            .collect()
    }

    #[actix_web::test]
    async fn pending_games_are_unenriched_arena_outcomes() {
        use crate::arena::parse::GameStatus;
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        seed_outcome(&pool, "g1", GameSource::OfficialArena, Some("me")).await;
        seed_outcome(&pool, "g2", GameSource::OfficialArena, None).await;
        seed_outcome(&pool, "g3", GameSource::Custom, None).await;
        upsert_arena_game(
            &pool,
            "standard",
            "g2",
            &facts(GameStatus::Complete, Some(1)),
        )
        .await
        .unwrap();
        let pending = pending_arena_games(&pool, NOW, None, 100).await.unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].game_id, "g1");
        assert_eq!(pending[0].engine, "standard");
        assert_eq!(pending[0].you_id.as_deref(), Some("me"));
    }

    #[actix_web::test]
    async fn pending_games_include_pending_status() {
        use crate::arena::parse::GameStatus;
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        seed_outcome(&pool, "g1", GameSource::OfficialArena, None).await;
        upsert_arena_game(&pool, "standard", "g1", &facts(GameStatus::Pending, None))
            .await
            .unwrap();
        assert_eq!(pending_ids(&pool).await, ["g1"]);
    }

    #[actix_web::test]
    async fn retried_games_wait_for_their_backoff() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        seed_outcome(&pool, "g1", GameSource::OfficialArena, Some("me")).await;
        let status = record_arena_retry(&pool, "standard", "g1", NOW)
            .await
            .unwrap();
        assert_eq!(status, crate::arena::parse::GameStatus::Pending);
        assert_eq!(pending_ids_at(&pool, NOW + 299).await, Vec::<String>::new());
        assert_eq!(pending_ids_at(&pool, NOW + 300).await, ["g1"]);

        // The wait doubles with each attempt.
        record_arena_retry(&pool, "standard", "g1", NOW + 300)
            .await
            .unwrap();
        let row: (i64, i64) = sqlx::query_as(
            "SELECT attempts, next_attempt_at FROM arena_games WHERE game_id = 'g1'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(row, (2, NOW + 300 + 600));
    }

    #[actix_web::test]
    async fn retries_stop_at_the_attempt_cap() {
        use crate::arena::parse::GameStatus;
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        seed_outcome(&pool, "g1", GameSource::OfficialArena, Some("me")).await;
        // A row from before the retry columns existed: pending, no attempts, due now.
        upsert_arena_game(&pool, "standard", "g1", &facts(GameStatus::Pending, None))
            .await
            .unwrap();
        for attempt in 1..ARENA_MAX_ATTEMPTS {
            let status = record_arena_retry(&pool, "standard", "g1", NOW)
                .await
                .unwrap();
            assert_eq!(status, GameStatus::Pending, "attempt {attempt}");
        }
        let status = record_arena_retry(&pool, "standard", "g1", NOW)
            .await
            .unwrap();
        assert_eq!(status, GameStatus::Failed);
        assert_eq!(pending_ids_at(&pool, i64::MAX).await, Vec::<String>::new());
    }

    #[actix_web::test]
    async fn backed_off_games_do_not_block_newer_ones() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        for i in 0..150 {
            let id = format!("stuck{i:03}");
            seed_outcome(&pool, &id, GameSource::OfficialArena, Some("me")).await;
            record_arena_retry(&pool, "standard", &id, NOW)
                .await
                .unwrap();
        }
        seed_outcome(&pool, "new", GameSource::OfficialArena, Some("me")).await;
        assert_eq!(pending_ids_at(&pool, NOW).await, ["new"]);
    }

    #[actix_web::test]
    async fn pending_games_page_by_keyset() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        for i in 0..5 {
            seed_outcome(&pool, &format!("g{i}"), GameSource::OfficialArena, None).await;
        }
        // Nothing is written for these games, as when the worker skips them.
        let mut seen = Vec::new();
        let mut after: Option<PendingArenaGame> = None;
        loop {
            let page = pending_arena_games(&pool, NOW, after.as_ref(), 2)
                .await
                .unwrap();
            let Some(last) = page.last().cloned() else {
                break;
            };
            seen.extend(page.into_iter().map(|g| g.game_id));
            after = Some(last);
        }
        assert_eq!(seen, ["g0", "g1", "g2", "g3", "g4"]);
    }

    #[actix_web::test]
    async fn arena_retry_migration_is_idempotent() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        run_migrations(&pool).await;
        assert!(has_column(&pool, "arena_games", "attempts").await);
        assert!(has_column(&pool, "arena_games", "next_attempt_at").await);
    }

    #[actix_web::test]
    async fn missing_games_are_not_pending() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        seed_outcome(&pool, "g1", GameSource::OfficialArena, None).await;
        mark_arena_game_missing(&pool, "standard", "g1")
            .await
            .unwrap();
        assert_eq!(pending_ids(&pool).await.len(), 0);
        let row: (String, Option<i64>, Option<i64>) = sqlx::query_as(
            "SELECT status, created_at_us, placement FROM arena_games WHERE game_id = 'g1'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(row, ("missing".to_string(), None, None));
    }

    #[actix_web::test]
    async fn upsert_ratings_is_idempotent() {
        use crate::arena::parse::{RatingPoint, Ratings};
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        let ratings = Ratings {
            leaderboard_id: "lb".into(),
            season_id: "s1".into(),
            points: (1..=3)
                .map(|i| RatingPoint {
                    created_at_us: i,
                    display_score: 1000.0 + f64::from(i32::try_from(i).unwrap()),
                    smoothed_score: 900.0,
                })
                .collect(),
        };
        assert_eq!(
            upsert_ratings(&pool, "standard", &ratings).await.unwrap(),
            3
        );
        assert_eq!(
            upsert_ratings(&pool, "standard", &ratings).await.unwrap(),
            3
        );
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM arena_ratings")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(n, 3);
    }

    #[actix_web::test]
    async fn upsert_leaderboards_stores_game_type() {
        use crate::arena::parse::Leaderboard;
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        let lb = Leaderboard {
            id: "lb".into(),
            name: "Standard".into(),
            game_type: GameType::Standard,
            match_size: 4,
        };
        upsert_leaderboards(&pool, std::slice::from_ref(&lb))
            .await
            .unwrap();
        upsert_leaderboards(&pool, &[lb]).await.unwrap();
        let row: (String, String, i64) = sqlx::query_as(
            "SELECT name, game_type, match_size FROM arena_leaderboards WHERE leaderboard_id = 'lb'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            row,
            ("Standard".into(), GameType::Standard.as_str().into(), 4)
        );
    }

    #[actix_web::test]
    async fn entry_placement_overrides_derived() {
        use crate::arena::parse::GameStatus;
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        upsert_arena_game(
            &pool,
            "standard",
            "g1",
            &facts(GameStatus::Complete, Some(3)),
        )
        .await
        .unwrap();
        set_arena_placements(
            &pool,
            "standard",
            &[("g1".into(), 2), ("unknown".into(), 1)],
        )
        .await
        .unwrap();
        let p: Option<i64> =
            sqlx::query_scalar("SELECT placement FROM arena_games WHERE game_id = 'g1'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(p, Some(2));
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM arena_games")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(n, 1);
    }

    fn arena_facts(
        created_at_us: i64,
        placement: Option<u32>,
        death_turn: Option<u32>,
        death_cause: Option<&str>,
    ) -> crate::arena::parse::GameFacts {
        crate::arena::parse::GameFacts {
            status: crate::arena::parse::GameStatus::Complete,
            created_at_us: Some(created_at_us),
            placement,
            death_turn,
            death_cause: death_cause.map(str::to_owned),
        }
    }

    async fn seed_ratings(
        pool: &SqlitePool,
        leaderboard: &str,
        season: &str,
        points: &[(i64, f64)],
    ) {
        use crate::arena::parse::{RatingPoint, Ratings};
        let ratings = Ratings {
            leaderboard_id: leaderboard.into(),
            season_id: season.into(),
            points: points
                .iter()
                .map(|&(created_at_us, display_score)| RatingPoint {
                    created_at_us,
                    display_score,
                    smoothed_score: display_score - 1.0,
                })
                .collect(),
        };
        upsert_ratings(pool, "standard", &ratings).await.unwrap();
    }

    async fn seed_leaderboard(pool: &SqlitePool, id: &str, name: &str, match_size: u32) {
        let lb = crate::arena::parse::Leaderboard {
            id: id.into(),
            name: name.into(),
            game_type: GameType::Standard,
            match_size,
        };
        upsert_leaderboards(pool, &[lb]).await.unwrap();
    }

    #[actix_web::test]
    async fn history_includes_arena_facts() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        seed_outcome(&pool, "g1", GameSource::OfficialArena, Some("me")).await;
        upsert_arena_game(
            &pool,
            "standard",
            "g1",
            &arena_facts(2_000, Some(2), Some(364), Some("snake-collision")),
        )
        .await
        .unwrap();
        seed_ratings(&pool, "lb", "s1", &[(1_000, 50.0), (2_000, 53.5)]).await;

        let h = get_stats_history(&pool, &OutcomeFilter::default(), 10)
            .await
            .unwrap();
        assert_eq!(h.count, 1);
        let r = &h.data[0];
        assert_eq!(r.placement, Some(2));
        assert_eq!(r.death_turn, Some(364));
        assert_eq!(r.death_cause.as_deref(), Some("snake-collision"));
        assert_eq!(r.rating_after, Some(53.5));
        assert_eq!(r.rating_delta, Some(3.5));

        let o = get_outcomes(&pool, None, 10, 0).await.unwrap();
        assert_eq!(o.data[0].placement, Some(2));
        assert_eq!(o.data[0].death_turn, Some(364));
        assert_eq!(o.data[0].death_cause.as_deref(), Some("snake-collision"));
        assert_eq!(o.data[0].rating_after, Some(53.5));
        assert_eq!(o.data[0].rating_delta, Some(3.5));
    }

    #[actix_web::test]
    async fn rating_delta_resets_per_season() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        seed_leaderboard(&pool, "lb", "Standard", 4).await;
        seed_ratings(&pool, "lb", "s1", &[(1, 50.0), (2, 52.0)]).await;
        seed_ratings(&pool, "lb", "s2", &[(3, 40.0)]).await;

        let res = get_rating_series(&pool, &OutcomeFilter::default())
            .await
            .unwrap();
        assert_eq!(res.series.len(), 1);
        let deltas: Vec<Option<f64>> = res.series[0].points.iter().map(|p| p.delta).collect();
        assert_eq!(deltas, [None, Some(2.0), None]);
        let seasons: Vec<&str> = res.series[0]
            .points
            .iter()
            .map(|p| p.season_id.as_str())
            .collect();
        assert_eq!(seasons, ["s1", "s1", "s2"]);
        assert_eq!(
            res.series[0].points[0].at,
            "1970-01-01T00:00:00.000001000+00:00"
        );
    }

    #[actix_web::test]
    async fn params_comparison_averages_placement() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        seed_outcome(&pool, "g1", GameSource::OfficialArena, None).await;
        seed_outcome(&pool, "g2", GameSource::OfficialArena, None).await;
        for (id, at, placement) in [("g1", 10, 1), ("g2", 20, 3)] {
            upsert_arena_game(
                &pool,
                "standard",
                id,
                &arena_facts(at, Some(placement), None, None),
            )
            .await
            .unwrap();
        }
        seed_ratings(&pool, "lb", "s1", &[(10, 50.0), (20, 54.0)]).await;

        let rows = get_params_comparison(&pool, &OutcomeFilter::default(), true)
            .await
            .unwrap();
        assert_eq!(rows.count, 1);
        assert_eq!(rows.data[0].avg_placement, Some(2.0));
        assert_eq!(rows.data[0].avg_rating_delta, Some(4.0));
    }

    #[actix_web::test]
    async fn deaths_counts_causes_and_buckets() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        let games = [
            ("g1", Some(364), Some("self-collision")),
            ("g2", Some(30), Some("self-collision")),
            ("g3", Some(40), Some("head-collision")),
            ("g4", None, None),
        ];
        for (i, (id, turn, cause)) in (1..).zip(games) {
            seed_outcome(&pool, id, GameSource::OfficialArena, None).await;
            upsert_arena_game(&pool, "standard", id, &arena_facts(i, Some(1), turn, cause))
                .await
                .unwrap();
        }
        // Pending games and outcomes without Arena facts are not counted.
        seed_outcome(&pool, "g5", GameSource::OfficialArena, None).await;
        upsert_arena_game(
            &pool,
            "standard",
            "g5",
            &crate::arena::parse::GameFacts {
                status: crate::arena::parse::GameStatus::Pending,
                ..arena_facts(5, None, Some(7), Some("wall-collision"))
            },
        )
        .await
        .unwrap();
        seed_outcome(&pool, "g6", GameSource::OfficialArena, None).await;
        // A complete game where we were not found in the final frame is not counted either.
        seed_outcome(&pool, "g7", GameSource::OfficialArena, None).await;
        upsert_arena_game(&pool, "standard", "g7", &arena_facts(7, None, None, None))
            .await
            .unwrap();
        // A death with a cause but no turn is a death, not a survival.
        seed_outcome(&pool, "g8", GameSource::OfficialArena, None).await;
        upsert_arena_game(
            &pool,
            "standard",
            "g8",
            &arena_facts(8, Some(2), None, Some("wall-collision")),
        )
        .await
        .unwrap();

        let d = get_death_stats(&pool, &OutcomeFilter::default())
            .await
            .unwrap();
        assert_eq!(d.games, 5);
        assert_eq!(d.survived, 1);
        let causes: Vec<(&str, i64)> = d
            .causes
            .iter()
            .map(|c| (c.cause.as_str(), c.count))
            .collect();
        assert_eq!(
            causes,
            [
                ("self-collision", 2),
                ("head-collision", 1),
                ("wall-collision", 1)
            ]
        );
        let buckets: Vec<(i64, i64)> = d.turn_buckets.iter().map(|b| (b.start, b.count)).collect();
        assert_eq!(buckets, [(25, 2), (350, 1)]);

        let none = get_death_stats(
            &pool,
            &OutcomeFilter {
                params_hash: Some("0000000000000001"),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(none.games, 0);
    }

    #[actix_web::test]
    async fn rating_series_filtered_by_players() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        seed_leaderboard(&pool, "lb4", "Standard", 4).await;
        seed_leaderboard(&pool, "lb2", "Duels", 2).await;
        seed_ratings(&pool, "lb4", "s1", &[(1, 50.0), (3, 51.0)]).await;
        seed_ratings(&pool, "lb2", "s1", &[(2, 30.0)]).await;
        seed_outcome(&pool, "g1", GameSource::OfficialArena, None).await;
        upsert_arena_game(
            &pool,
            "standard",
            "g1",
            &arena_facts(2, Some(1), None, None),
        )
        .await
        .unwrap();

        let all = get_rating_series(&pool, &OutcomeFilter::default())
            .await
            .unwrap();
        assert_eq!(all.series.len(), 2);

        let duels = get_rating_series(
            &pool,
            &OutcomeFilter {
                player_count: Some(2),
                game_type: Some("standard"),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(duels.series.len(), 1);
        let s = &duels.series[0];
        assert_eq!(s.name, "Duels");
        assert_eq!(s.leaderboard_id, "lb2");
        assert_eq!(s.game_type, GameType::Standard);
        assert_eq!(s.players, 2);
        assert_eq!(s.points.len(), 1);
        assert_eq!(s.points[0].game_id.as_deref(), Some("g1"));
        assert_eq!(s.points[0].rating, 30.0);
        assert_eq!(s.points[0].smoothed, 29.0);
    }

    #[actix_web::test]
    async fn rating_series_empty_for_non_arena_source() {
        let pool = memory_pool().await;
        run_migrations(&pool).await;
        seed_leaderboard(&pool, "lb", "Standard", 4).await;
        seed_ratings(&pool, "lb", "s1", &[(1, 50.0)]).await;
        let custom = OutcomeFilter {
            source: Some("custom"),
            ..Default::default()
        };
        assert!(
            get_rating_series(&pool, &custom)
                .await
                .unwrap()
                .series
                .is_empty()
        );
        let arena = OutcomeFilter {
            source: Some("official_arena"),
            ..Default::default()
        };
        assert_eq!(
            get_rating_series(&pool, &arena).await.unwrap().series.len(),
            1
        );
    }
}
