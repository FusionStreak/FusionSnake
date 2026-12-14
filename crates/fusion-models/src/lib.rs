use serde::{Deserialize, Serialize};
use std::fmt;
use std::string::String;
use utoipa::ToSchema;

/// Where a game originated from, detected via the HTTP `User-Agent` header.
///
/// Stored as a lowercase string in `SQLite` for backward compatibility —
/// older rows without this column are treated as [`GameSource::Unknown`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum GameSource {
    /// Official Battlesnake engine (`BattlesnakeEngine/*`).
    Official,
    /// Official Battlesnake Arena (`BattlesnakeArena/*`).
    OfficialArena,
    /// A custom / local game runner.
    Custom,
    /// Source could not be determined (legacy rows or missing header).
    Unknown,
}

impl GameSource {
    /// Detect the game source from a raw `User-Agent` header value.
    #[must_use]
    pub fn from_user_agent(ua: Option<&str>) -> Self {
        match ua {
            Some(s) if s.contains("BattlesnakeArena") => Self::OfficialArena,
            Some(s) if s.contains("BattlesnakeEngine") => Self::Official,
            Some(_) => Self::Custom,
            None => Self::Unknown,
        }
    }

    /// The string stored in `SQLite`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Official => "official",
            Self::OfficialArena => "official_arena",
            Self::Custom => "custom",
            Self::Unknown => "unknown",
        }
    }
}

impl fmt::Display for GameSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<Option<String>> for GameSource {
    fn from(val: Option<String>) -> Self {
        match val.as_deref() {
            Some("official") => Self::Official,
            Some("official_arena") => Self::OfficialArena,
            Some("custom") => Self::Custom,
            _ => Self::Unknown,
        }
    }
}

/// The game mode being played, taken from the game's `ruleset.name`.
///
/// The player count is not part of the mode: a Duel (1v1) is a
/// [`GameType::Standard`] game with two snakes. Board size is not part of it
/// either, since any mode can be played on 7x7, 11x11 or 19x19 boards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum GameType {
    /// Ruleset `standard`, including two-player Duels.
    Standard,
    /// Ruleset `solo`: a single snake.
    Solo,
    /// Ruleset `royale`.
    BattleRoyal,
    /// Ruleset `constrictor`.
    Constrictor,
    /// Any other ruleset name.
    Unknown,
}

impl GameType {
    /// Classify a game by its `ruleset.name`.
    #[must_use]
    pub fn from_game(game: &Game) -> Self {
        match game.ruleset.name.trim().to_ascii_lowercase().as_str() {
            "standard" => Self::Standard,
            "solo" => Self::Solo,
            "royale" => Self::BattleRoyal,
            "constrictor" => Self::Constrictor,
            _ => Self::Unknown,
        }
    }

    /// The string stored in `SQLite`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Solo => "solo",
            Self::BattleRoyal => "battle_royal",
            Self::Constrictor => "constrictor",
            Self::Unknown => "unknown",
        }
    }
}

impl fmt::Display for GameType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<Option<String>> for GameType {
    fn from(val: Option<String>) -> Self {
        match val.as_deref() {
            Some("standard") => Self::Standard,
            Some("solo") => Self::Solo,
            Some("battle_royal" | "battle_royale") => Self::BattleRoyal,
            Some("constrictor") => Self::Constrictor,
            _ => Self::Unknown,
        }
    }
}

/// Royale settings object
///
/// This object contains the shrink every n turns of the royale settings.
///
/// Defined in: [BattleSnakes Docs > API Reference > Objects > RuleSettings](https://docs.battlesnake.com/api/objects/ruleset-settings)
///
/// # Attributes
///
/// * `shrink_every_n_turns` - In Royale mode, the number of turns between generating new hazards (shrinking the safe board space).
///
/// # Examples
///
/// ```
/// use fusion_models::RoyaleSettings;
///
/// let royale_settings = RoyaleSettings {
///    shrink_every_nturns: 10,
/// };
/// ```
#[derive(Deserialize, Serialize, Debug, ToSchema)]
pub struct RoyaleSettings {
    #[serde(rename = "shrinkEveryNTurns")]
    /// The number of turns between generating new hazards (shrinking the safe board space).
    pub shrink_every_nturns: u32,
}

/// Squad settings object
///
/// This object contains the allow body collisions, shared elimination, shared health, and shared length of the squad settings.
///
/// Defined in: [BattleSnakes Docs > API Reference > Objects > RuleSettings](https://docs.battlesnake.com/api/objects/ruleset-settings)
///
/// # Attributes
///
/// * `allow_body_collisions` - In Squad mode, allow members of the same squad to move over each other without dying.
/// * `shared_elimination` - In Squad mode, all squad members are eliminated when one is eliminated.
/// * `shared_health` - In Squad mode, all squad members share health.
/// * `shared_length` - In Squad mode, all squad members share length.
///
/// # Examples
/// ```
/// use fusion_models::SquadSettings;
///
/// let squad_settings = SquadSettings {
///     allow_body_collisions: true,
///     shared_elimination: true,
///     shared_health: true,
///     shared_length: true,
/// };
/// ```
#[allow(clippy::struct_excessive_bools)]
#[derive(Deserialize, Serialize, Debug, ToSchema)]

pub struct SquadSettings {
    #[serde(rename = "allowBodyCollisions")]
    pub allow_body_collisions: bool,
    #[serde(rename = "sharedElimination")]
    pub shared_elimination: bool,
    #[serde(rename = "sharedHealth")]
    pub shared_health: bool,
    #[serde(rename = "sharedLength")]
    pub shared_length: bool,
}

#[derive(Deserialize, Serialize, Debug, ToSchema)]

/// Ruleset settings object
///
/// This object contains the food spawn chance, minimum food, hazard damage per turn, royale settings, and squad settings of the ruleset settings.
///
/// Defined in: [BattleSnakes Docs > API Reference > Objects > RuleSettings](https://docs.battlesnake.com/api/objects/ruleset-settings)
///
/// # Attributes
///
/// * `food_spawn_chance` - The chance of spawning food on any open tile on the board.
/// * `minimum_food` - The minimum number of food items that will be present on the board at any given time.
/// * `hazard_damage_per_turn` - The amount of damage that hazards will deal to snakes each turn.
/// * `royale` - Royale settings of the ruleset settings.
/// * `squad` - Squad settings of the ruleset settings.
///
/// # Examples
///
/// ```
/// use fusion_models::{RoyaleSettings, RulesetSettings, SquadSettings};
///
/// let royale_settings = RoyaleSettings {
///     shrink_every_nturns: 10,
/// };
///
/// let squad_settings = SquadSettings {
///     allow_body_collisions: true,
///     shared_elimination: true,
///     shared_health: true,
///     shared_length: true,
/// };
///
/// let ruleset_settings = RulesetSettings {
///     food_spawn_chance: 15,
///     minimum_food: 1,
///     hazard_damage_per_turn: 15,
///     royale: royale_settings,
///     squad: squad_settings,
/// };
/// ```
pub struct RulesetSettings {
    #[serde(rename = "foodSpawnChance")]
    pub food_spawn_chance: u32,
    #[serde(rename = "minimumFood")]
    pub minimum_food: u32,
    #[serde(rename = "hazardDamagePerTurn")]
    pub hazard_damage_per_turn: u32,
    pub royale: RoyaleSettings,
    pub squad: SquadSettings,
}

/// Ruleset object
///
/// This object contains the name, version, and settings of the ruleset.
///
/// Defined in: [BattleSnakes Docs > API Reference > Objects > Ruleset](https://docs.battlesnake.com/api/objects/ruleset)
///
/// # Attributes
///
/// * `name` - Name of the ruleset being used to run this game. Example: "standard"
/// * `version` - The release version of the [Rules](https://github.com/BattlesnakeOfficial/rules) module used in this game. Example: "version": "v1.2.3"
/// * `settings` - A collection of [specific settings](https://docs.battlesnake.com/api/objects/ruleset-settings) being used by the current game that control how the rules are applied.
///
/// # Examples
///
/// ```
/// use fusion_models::{Ruleset, RulesetSettings, RoyaleSettings, SquadSettings};
///
/// let ruleset_settings = RulesetSettings {
///     food_spawn_chance: 15,
///     minimum_food: 1,
///     hazard_damage_per_turn: 15,
///     royale: RoyaleSettings { shrink_every_nturns: 10 },
///     squad: SquadSettings {
///         allow_body_collisions: true,
///         shared_elimination: true,
///         shared_health: true,
///         shared_length: true,
///     },
/// };
///
/// let ruleset = Ruleset {
///     name: "standard".to_string(),
///     version: "v1".to_string(),
///     settings: ruleset_settings,
/// };
/// ```
#[derive(Deserialize, Serialize, Debug, ToSchema)]

pub struct Ruleset {
    pub name: String,
    pub version: String,
    pub settings: RulesetSettings,
}

/// Game object
///
/// This object contains the ID of the game, the ruleset of the game, and the timeout of the game.
///
/// Defined in: [BattleSnakes Docs > API Reference > Objects > Game](https://docs.battlesnake.com/api/objects/game)
///
/// # Attributes
///
/// * `id` - A unique identifier for this Game. Example: "totally-unique-game-id"
/// * `ruleset` - Information about the ruleset being used to run this game. Example: {"name": "standard", "version": "v1.2.3"}
/// * `timeout` - How much time your snake has to respond to requests for this Game. Example: 500
/// * `map` - The name of the map being used for this game. Example: "standard"
/// * `source` - The source of the game. One of:
///     * "tournament" - The game is part of a tournament.
///     * "league" - for League Arenas.
///     * " arena" - for all other Arenas.
///     * "challenge" - for games created by a challenge.
///     * "custom" - for all other games.
///
/// # Examples
///
/// ```
/// use std::collections::HashMap;
/// use serde_json::Value;
/// use fusion_models::{Game, Ruleset, RulesetSettings, RoyaleSettings, SquadSettings};
///
/// let ruleset = Ruleset {
///     name: "standard".to_string(),
///     version: "v1".to_string(),
///     settings: RulesetSettings {
///         food_spawn_chance: 15,
///         minimum_food: 1,
///         hazard_damage_per_turn: 15,
///         royale: RoyaleSettings { shrink_every_nturns: 10 },
///         squad: SquadSettings {
///             allow_body_collisions: true,
///             shared_elimination: true,
///             shared_health: true,
///             shared_length: true,
///         },
///     },
/// };
///
/// let game = Game {
///     id: "game-id".to_string(),
///     ruleset,
///     timeout: 500,
///     map: "standard".to_string(),
///     source: "custom".to_string(),
/// };
/// ```
#[derive(Deserialize, Serialize, Debug, ToSchema)]
pub struct Game {
    pub id: String,
    pub ruleset: Ruleset,
    pub timeout: u32,
    pub map: String,
    pub source: String,
}

/// Board object
///
/// This object contains the height, width, food, snakes, and hazards of the board.
///
/// Defined in: [BattleSnakes Docs > API Reference > Objects > Board](https://docs.battlesnake.com/api/objects/board)
///
/// # Attributes
///
/// * `height` - The number of rows in the y-axis of the game board. Example: 11
/// * `width` - The number of columns in the x-axis of the game board. Example: 11
/// * `food` - Array of coordinates representing food locations on the game board. Example: [{"x": 5, "y": 5}, ..., {"x": 2, "y": 6}]
/// * `snakes` - Array of coordinates representing hazardous locations on the game board. Example: [{"x": 0, "y": 0}, ..., {"x": 0, "y": 1}]
/// * `hazards` - Array of [Battlesnake Objects](https://docs.battlesnake.com/api/objects/battlesnake) representing all Battlesnakes remaining on the game board (including yourself if you haven't been eliminated). Example: [{"id": "snake-one", ...}, ...]
///
/// # Example
///
/// ```json
/// {
///   "height": 11,
///   "width": 11,
///   "food": [
///     {"x": 5, "y": 5},
///     {"x": 9, "y": 0},
///     {"x": 2, "y": 6}
///   ],
///   "hazards": [
///     {"x": 0, "y": 0},
///     {"x": 0, "y": 1},
///     {"x": 0, "y": 2}
///   ],
///   "snakes": [
///     {"id": "snake-one", ... },
///     {"id": "snake-two", ... },
///     {"id": "snake-three", ... }
///   ]
/// }
/// ```
#[derive(Deserialize, Serialize, Debug, ToSchema)]
pub struct Board {
    pub height: u8,
    pub width: u8,
    pub food: Vec<Coord>,
    pub snakes: Vec<Battlesnake>,
    pub hazards: Vec<Coord>,
}

/// Customization object
///
/// This object contains the color, head, and tail of the customization.
///
/// Defined in: [BattleSnakes Docs > API Reference > Objects > Battlesnake](https://docs.battlesnake.com/api/objects/battlesnake)
///
/// # Attributes
///
/// * `color` - The color of the Battlesnake in hex format. Example: "#888888"
/// * `head` - The head of the Battlesnake. Example: "default"
/// * `tail` - The tail of the Battlesnake. Example: "default"
#[derive(Deserialize, Serialize, Debug, ToSchema)]
pub struct Customization {
    pub color: String,
    pub head: String,
    pub tail: String,
}

/// Battlesnake object
///
/// This object contains the id, name, health, body, head, length, latency, shout, squad, and customizations of the Battlesnake.
///
/// Defined in: [BattleSnakes Docs > API Reference > Objects > Battlesnake](https://docs.battlesnake.com/api/objects/battlesnake)
///
/// # Attributes
///
/// * `id` - Unique identifier for this Battlesnake in the context of the current Game.Example: "totally-unique-snake-id"
/// * `name` - Name given to this Battlesnake by its author.Example: "Sneky `McSnek` Face"
/// * `health` - Health value of this Battlesnake, between 0 and 100 inclusively.Example: 54
/// * `body` - Array of coordinates representing this Battlesnake's location on the game board. This array is ordered from head to tail.Example: [{"x": 0, "y": 0}, ..., {"x": 2, "y": 0}]
/// * `head` - Coordinates for this Battlesnake's head. Equivalent to the first element of the body array.Example: {"x": 0, "y": 0}
/// * `length` - Length of this Battlesnake from head to tail. Equivalent to the length of the body array.Example: 3
/// * `latency` - The previous response time of this Battlesnake, in milliseconds. If the Battlesnake timed out and failed to respond, the game timeout will be returned (game.timeout)Example: "500"
/// * `shout` - Message shouted by this Battlesnake on the previous turn.Example: "why are we shouting??"
/// * `squad` - The squad that the Battlesnake belongs to. Used to identify squad members in Squad Mode games.Example: "1"
/// * `customizations` - The collection of customizations that control how this Battlesnake is displayed. Example: {"color":"#888888", "head":"default", "tail":"default" }
///
/// # Example
///
/// ```json
/// {
///   "id": "totally-unique-snake-id",
///   "name": "Sneky McSnek Face",
///   "health": 54,
///   "body": [
///     {"x": 0, "y": 0},
///     {"x": 1, "y": 0},
///     {"x": 2, "y": 0}
///   ],
///   "latency": "123",
///   "head": {"x": 0, "y": 0},
///   "length": 3,
///   "shout": "why are we shouting??",
///   "squad": "1",
///   "customizations":{
///     "color":"#26CF04",
///     "head":"smile",
///     "tail":"bolt"
///   }
/// }
/// ```
#[derive(Deserialize, Serialize, Debug, ToSchema)]
pub struct Battlesnake {
    pub id: String,
    pub name: String,
    pub health: u32,
    pub body: Vec<Coord>,
    pub head: Coord,
    pub length: u32,
    pub latency: String,
    pub shout: Option<String>,
    pub squad: Option<String>,
    pub customizations: Customization,
}

/// Coord object
///
/// This object contains the x and y coordinates of the Coord.
///
/// # Attributes
///
/// * `x` - The x-coordinate of the Coord. Example: 5
/// * `y` - The y-coordinate of the Coord. Example: 5
#[derive(Deserialize, Serialize, Debug, Clone, Copy, PartialEq, Eq, Hash, ToSchema)]
pub struct Coord {
    pub x: i8,
    pub y: i8,
}

impl Coord {
    #[must_use]
    pub fn new(x: i8, y: i8) -> Self {
        Self { x, y }
    }

    #[must_use]
    pub fn distance_to(self, other: Coord) -> u8 {
        self.x.abs_diff(other.x) + self.y.abs_diff(other.y)
    }
}
/// `GameState` object
///
/// This object contains the game, turn, board, and you of the `GameState`.
///
/// # Attributes
///
/// * `game` - The game object of the `GameState`.
/// * `turn` - The turn of the `GameState`.
/// * `board` - The board object of the `GameState`.
/// * `you` - The Battlesnake object of the `GameState`.
#[derive(Deserialize, Serialize, Debug, ToSchema)]
pub struct GameState {
    pub game: Game,
    pub turn: i32,
    pub board: Board,
    pub you: Battlesnake,
}

#[cfg(test)]
mod tests {
    use super::{Game, GameType};

    fn game(ruleset: &str) -> Game {
        serde_json::from_value(serde_json::json!({
            "id": "g",
            "ruleset": {
                "name": ruleset,
                "version": "v1.2.3",
                "settings": {
                    "foodSpawnChance": 15,
                    "minimumFood": 1,
                    "hazardDamagePerTurn": 14,
                    "royale": { "shrinkEveryNTurns": 25 },
                    "squad": {
                        "allowBodyCollisions": false,
                        "sharedElimination": false,
                        "sharedHealth": false,
                        "sharedLength": false
                    }
                }
            },
            "timeout": 500,
            "map": "standard",
            "source": "league"
        }))
        .expect("valid game")
    }

    #[test]
    fn game_type_comes_from_ruleset_name() {
        assert_eq!(GameType::from_game(&game("standard")), GameType::Standard);
        assert_eq!(GameType::from_game(&game(" Standard ")), GameType::Standard);
        assert_eq!(GameType::from_game(&game("solo")), GameType::Solo);
        assert_eq!(GameType::from_game(&game("royale")), GameType::BattleRoyal);
        assert_eq!(
            GameType::from_game(&game("constrictor")),
            GameType::Constrictor
        );
        assert_eq!(GameType::from_game(&game("duel")), GameType::Unknown);
        assert_eq!(GameType::from_game(&game("wrapped")), GameType::Unknown);
    }

    #[test]
    fn game_type_round_trips_through_storage_string() {
        for t in [
            GameType::Standard,
            GameType::Solo,
            GameType::BattleRoyal,
            GameType::Constrictor,
            GameType::Unknown,
        ] {
            assert_eq!(GameType::from(Some(t.as_str().to_owned())), t);
        }
    }
}
