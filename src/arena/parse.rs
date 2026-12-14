//! Pure parsers for Arena API responses. Nothing here does I/O.

use fusion_models::GameType;
use serde_json::Value;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// The `status` of an `arena_games` row. [`parse_game`] only returns `Complete` or `Pending`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameStatus {
    /// Finished, with facts read from the final frame.
    Complete,
    /// Not finished yet, or the last fetch failed: retried with backoff.
    Pending,
    /// The Arena answered `404`. Never retried.
    Missing,
    /// Still pending after the last allowed attempt. Never retried.
    Failed,
}

impl GameStatus {
    /// The string stored in `arena_games.status`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Pending => "pending",
            Self::Missing => "missing",
            Self::Failed => "failed",
        }
    }

    /// Parses a stored status string.
    #[must_use]
    pub fn from_db(s: &str) -> Option<Self> {
        [Self::Complete, Self::Pending, Self::Missing, Self::Failed]
            .into_iter()
            .find(|st| st.as_str() == s)
    }
}

/// Facts about our own snake in one Arena game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameFacts {
    pub status: GameStatus,
    /// `Game.Created`, microseconds since the Unix epoch.
    pub created_at_us: Option<i64>,
    pub placement: Option<u32>,
    pub death_turn: Option<u32>,
    pub death_cause: Option<String>,
}

fn str_at<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn death_turn(snake: &Value) -> Option<u32> {
    snake
        .get("Death")
        .and_then(|d| d.get("Turn"))
        .and_then(Value::as_u64)
        .and_then(|t| u32::try_from(t).ok())
}

/// Parses `GET /api/games/{id}`, extracting facts about our snake only.
///
/// Our snake is matched by `Snakes[].ID == you_id`, then by `Snakes[].Name == you_name`.
///
/// # Errors
/// Returns a message if the `Game` object is missing.
pub fn parse_game(
    json: &Value,
    you_id: Option<&str>,
    you_name: Option<&str>,
) -> Result<GameFacts, String> {
    let game = json.get("Game").ok_or("missing Game")?;
    let last_frame = json.get("LastFrame").filter(|f| !f.is_null());
    let created_at_us = str_at(game, "Created").and_then(|c| c.parse::<i64>().ok());
    let complete = str_at(game, "Status") == Some("complete");
    let (Some(frame), true) = (last_frame, complete) else {
        return Ok(GameFacts {
            status: GameStatus::Pending,
            created_at_us,
            placement: None,
            death_turn: None,
            death_cause: None,
        });
    };

    let snakes = frame
        .get("Snakes")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let me = you_id
        .and_then(|id| snakes.iter().position(|s| str_at(s, "ID") == Some(id)))
        .or_else(|| {
            you_name.and_then(|n| snakes.iter().position(|s| str_at(s, "Name") == Some(n)))
        });
    let mut facts = GameFacts {
        status: GameStatus::Complete,
        created_at_us,
        placement: None,
        death_turn: None,
        death_cause: None,
    };
    if let Some(i) = me {
        let deaths: Vec<Option<u32>> = snakes.iter().map(death_turn).collect();
        facts.placement = placements(&deaths).get(i).copied();
        facts.death_turn = deaths[i];
        facts.death_cause = snakes[i]
            .get("Death")
            .and_then(|d| str_at(d, "Cause"))
            .map(str::to_owned);
    }
    Ok(facts)
}

/// Placement of each snake from its death turn (`None` = survived).
///
/// A snake's placement is 1 plus the number of snakes that outlived it; survivors outlive every
/// dead snake and equal death turns share a placement.
#[must_use]
pub fn placements(deaths: &[Option<u32>]) -> Vec<u32> {
    deaths
        .iter()
        .map(|d| {
            let outlived_by = deaths
                .iter()
                .filter(|o| match (d, o) {
                    (Some(a), Some(b)) => b > a,
                    (Some(_), None) => true,
                    (None, _) => false,
                })
                .count();
            1 + u32::try_from(outlived_by).unwrap_or(u32::MAX - 1)
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct RatingPoint {
    pub created_at_us: i64,
    pub display_score: f64,
    pub smoothed_score: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ratings {
    pub leaderboard_id: String,
    pub season_id: String,
    pub points: Vec<RatingPoint>,
}

/// Parses an RFC 3339 timestamp into microseconds since the Unix epoch.
///
/// # Errors
/// Returns a message if the string is not valid RFC 3339 or is out of range.
pub fn rfc3339_to_us(s: &str) -> Result<i64, String> {
    let dt = OffsetDateTime::parse(s, &Rfc3339).map_err(|e| format!("bad timestamp '{s}': {e}"))?;
    i64::try_from(dt.unix_timestamp_nanos() / 1_000).map_err(|e| format!("timestamp '{s}': {e}"))
}

/// Parses the ratings-history response.
///
/// # Errors
/// Returns a message if a required field is missing or malformed.
pub fn parse_ratings(json: &Value) -> Result<Ratings, String> {
    let field = |k: &str| {
        str_at(json, k)
            .map(str::to_owned)
            .ok_or_else(|| format!("ratings: missing {k}"))
    };
    let points = json
        .get("points")
        .and_then(Value::as_array)
        .ok_or("ratings: missing points")?
        .iter()
        .map(|p| {
            let num = |k: &str| {
                p.get(k)
                    .and_then(Value::as_f64)
                    .ok_or_else(|| format!("ratings point: missing {k}"))
            };
            let created =
                str_at(p, "game_created_at").ok_or("ratings point: missing game_created_at")?;
            Ok(RatingPoint {
                created_at_us: rfc3339_to_us(created)?,
                display_score: num("display_score")?,
                smoothed_score: num("smoothed_score")?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Ratings {
        leaderboard_id: field("leaderboard_id")?,
        season_id: field("season_id")?,
        points,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leaderboard {
    pub id: String,
    pub name: String,
    pub game_type: GameType,
    pub match_size: u32,
}

fn map_game_type(s: &str) -> GameType {
    match s.to_ascii_lowercase().as_str() {
        "standard" => GameType::Standard,
        "royale" => GameType::BattleRoyal,
        "constrictor" => GameType::Constrictor,
        "solo" => GameType::Solo,
        _ => GameType::Unknown,
    }
}

/// Parses the leaderboards list.
///
/// # Errors
/// Returns a message if the body is not an array or an entry lacks a required field.
pub fn parse_leaderboards(json: &Value) -> Result<Vec<Leaderboard>, String> {
    json.as_array()
        .ok_or("leaderboards: expected an array")?
        .iter()
        .map(|l| {
            let text = |k: &str| {
                str_at(l, k)
                    .map(str::to_owned)
                    .ok_or_else(|| format!("leaderboard: missing {k}"))
            };
            let match_size = l
                .get("match_size")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or("leaderboard: missing match_size")?;
            Ok(Leaderboard {
                id: text("id")?,
                name: text("name")?,
                game_type: map_game_type(&text("game_type")?),
                match_size,
            })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryGames {
    /// `(game_id, our placement)`, finished games only.
    pub placements: Vec<(String, u32)>,
    /// Our snake's name, from `snakes[].name` where `id == snake_id`.
    pub our_name: Option<String>,
}

/// Parses the entry games list, keeping only our own snake's placement.
///
/// # Errors
/// Returns a message if the body is not an array or a game lacks an `id`.
pub fn parse_entry_games(json: &Value, snake_id: &str) -> Result<EntryGames, String> {
    let games = json.as_array().ok_or("entry games: expected an array")?;
    let mut out = EntryGames {
        placements: Vec::new(),
        our_name: None,
    };
    for g in games {
        let id = str_at(g, "id").ok_or("entry game: missing id")?;
        let me = g
            .get("snakes")
            .and_then(Value::as_array)
            .and_then(|s| s.iter().find(|s| str_at(s, "id") == Some(snake_id)));
        let Some(me) = me else { continue };
        if out.our_name.is_none() {
            out.our_name = str_at(me, "name").map(str::to_owned);
        }
        let placement = me
            .get("placement")
            .and_then(Value::as_u64)
            .and_then(|p| u32::try_from(p).ok());
        if str_at(g, "status") == Some("finished")
            && let Some(p) = placement
        {
            out.placements.push((id.to_owned(), p));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }
    fn complete() -> Value {
        fixture(include_str!("fixtures/game_complete.json"))
    }

    #[test]
    fn parse_game_finds_our_death_and_placement() {
        let f = parse_game(&complete(), Some("you-id"), None).unwrap();
        assert!(matches!(f.status, GameStatus::Complete));
        assert_eq!(
            (f.placement, f.death_turn, f.death_cause.as_deref()),
            (Some(2), Some(364), Some("self-collision"))
        );
        assert_eq!(f.created_at_us, Some(1_797_210_732_279_323));
    }

    #[test]
    fn parse_game_falls_back_to_name() {
        let f = parse_game(&complete(), None, Some("FusionSnake")).unwrap();
        assert_eq!((f.placement, f.death_turn), (Some(2), Some(364)));
    }

    #[test]
    fn parse_game_without_match_leaves_fields_null() {
        let f = parse_game(&complete(), Some("nope"), None).unwrap();
        assert!(matches!(f.status, GameStatus::Complete));
        assert_eq!(
            (f.placement, f.death_turn, f.death_cause),
            (None, None, None)
        );
    }

    #[test]
    fn parse_game_running_is_pending() {
        let f = parse_game(
            &fixture(include_str!("fixtures/game_running.json")),
            Some("you-id"),
            None,
        )
        .unwrap();
        assert!(matches!(f.status, GameStatus::Pending));
    }

    #[test]
    fn placement_ties_share_rank() {
        assert_eq!(
            placements(&[None, Some(364), Some(358), Some(102)]),
            vec![1, 2, 3, 4]
        );
        assert_eq!(placements(&[Some(50), Some(50)]), vec![1, 1]);
        assert_eq!(placements(&[None, None, Some(10)]), vec![1, 1, 3]);
    }

    #[test]
    fn ratings_points_in_microseconds() {
        let r = parse_ratings(&fixture(include_str!("fixtures/ratings.json"))).unwrap();
        assert_eq!(r.season_id, "s1");
        assert_eq!(r.points.len(), 3);
        assert_eq!(r.points[1].created_at_us, 1_797_210_732_279_323);
    }

    #[test]
    fn leaderboards_map_game_type() {
        let l = parse_leaderboards(&fixture(include_str!("fixtures/leaderboards.json"))).unwrap();
        assert_eq!(l.len(), 4);
        let duels = l.iter().find(|l| l.name == "Duels 11x11").unwrap();
        assert_eq!((duels.game_type, duels.match_size), (GameType::Standard, 2));
        let royale = l.iter().find(|l| l.name == "Royale 11x11").unwrap();
        assert_eq!(royale.game_type, GameType::BattleRoyal);
    }

    #[test]
    fn entry_games_extracts_our_placement_and_name() {
        let e = parse_entry_games(
            &fixture(include_str!("fixtures/entry_games.json")),
            "52bbc1d4-c9b2-47c8-8952-7e05339bbf9b",
        )
        .unwrap();
        assert_eq!(e.placements.len(), 2);
        assert_eq!(e.placements[0].1, 2);
        assert_eq!(e.placements[1].1, 4);
        assert_eq!(e.our_name.as_deref(), Some("FusionSnake"));
    }
}
