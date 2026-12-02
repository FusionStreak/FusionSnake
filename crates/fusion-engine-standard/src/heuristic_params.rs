//! Runtime-tunable heuristic parameters for move evaluation.
//!
//! All scoring penalties, bonuses, thresholds, and weight ratios used by
//! [`crate::engine::get_move_with_params`] are collected here so the ML
//! training pipeline can push optimised values at runtime via
//! `POST /standard/config`.
//!
//! On startup the snake tries to load `engines/standard/params.json` inside
//! the database directory (see [`params_file_path`]), or the
//! `STANDARD_ENGINE_PARAMS_FILE` / `PARAMS_FILE` override. If the file is
//! missing or corrupt it falls back to [`HeuristicParams::default()`] which
//! mirrors the original hard-coded values.

use log::{info, warn};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use utoipa::ToSchema;

/// Every tunable constant used in the move-decision algorithm.
///
/// Missing fields take their [`Default`] value, so params files written by
/// older versions keep loading when a field is added.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct HeuristicParams {
    // ── evaluation function weights (used by tree search) ────────────────
    /// Weight for Voronoi area control in the evaluation function.
    pub eval_area_weight: u16,
    /// Weight for health scoring in the evaluation function.
    pub eval_health_weight: u16,
    /// Weight for food proximity in the evaluation function.
    pub eval_food_weight: u16,
    /// Weight for length advantage in the evaluation function.
    pub eval_length_weight: u16,
    /// Bonus score when adjacent to a shorter enemy head (kill opportunity).
    pub eval_aggression_bonus: u16,

    // ── safety heuristics (ported from single-ply engine) ────────────────
    /// Penalty when flood-fill reachable area is less than our body length
    /// (self-trap detection).  Applied proportionally to the shortfall.
    pub eval_trap_penalty: u16,
    /// Penalty per body segment (any snake) at Manhattan distance 1 from
    /// our head.
    pub eval_body_proximity_penalty: u16,
    /// Penalty (per axis) when our head is within 1 tile of a board edge.
    pub eval_edge_penalty: u16,
    /// Penalty when our head is adjacent (distance ≤ 1) to an enemy head
    /// of equal or greater length (dangerous head-to-head situation).
    pub eval_h2h_danger_penalty: u16,

    // ── food targeting ───────────────────────────────────────────────────
    /// Discount (0–100%) applied to food proximity score when the nearest
    /// food is contested by a longer-or-equal enemy.
    pub eval_food_contest_discount: u16,

    // ── health-adaptive thresholds ───────────────────────────────────────
    /// Health below this triggers "desperate" mode (food score boosted).
    pub health_threshold_desperate: u16,
    /// Health below this (but above desperate) triggers "balanced" mode.
    pub health_threshold_balanced: u16,
    /// Food score multiplier while desperate (1–10).
    pub eval_desperate_food_mult: u16,
    /// Area score multiplier while healthy (1–10).
    pub eval_healthy_area_mult: u16,
    /// Length score multiplier while healthy (1–10).
    pub eval_healthy_length_mult: u16,

    // ── search parameters ────────────────────────────────────────────────
    /// Fraction of the game timeout to use for search (1–90, as a percentage).
    /// Default 50 means use 50% of the timeout for search.
    pub search_time_pct: u8,
}

impl Default for HeuristicParams {
    /// Original hard-coded values — guaranteed baseline behaviour.
    fn default() -> Self {
        Self {
            // evaluation function
            eval_area_weight: 10,
            eval_health_weight: 2,
            eval_food_weight: 5,
            eval_length_weight: 8,
            eval_aggression_bonus: 30,
            // safety heuristics
            eval_trap_penalty: 50,
            eval_body_proximity_penalty: 3,
            eval_edge_penalty: 2,
            eval_h2h_danger_penalty: 30,
            // food targeting
            eval_food_contest_discount: 50,
            // health-adaptive thresholds
            health_threshold_desperate: 30,
            health_threshold_balanced: 60,
            eval_desperate_food_mult: 3,
            eval_healthy_area_mult: 2,
            eval_healthy_length_mult: 2,
            // search
            search_time_pct: 50,
        }
    }
}

impl HeuristicParams {
    /// Attempt to load parameters from a JSON file.
    /// Returns `None` if the file is missing or cannot be parsed.
    #[must_use]
    pub fn load_from_file(path: &Path) -> Option<Self> {
        match std::fs::read_to_string(path) {
            Ok(contents) => match serde_json::from_str::<Self>(&contents) {
                Ok(params) => {
                    info!("Loaded heuristic params from {}", path.display());
                    Some(params)
                }
                Err(e) => {
                    warn!(
                        "Failed to parse heuristic params from {}: {e}",
                        path.display()
                    );
                    None
                }
            },
            Err(_) => None,
        }
    }

    /// Persist the current parameters to a JSON file for crash recovery.
    ///
    /// Returns `Err` if the file cannot be written (e.g. due to permissions or disk issues).
    ///
    /// # Errors
    ///
    /// - `Err(String)` if serialization fails or if the file cannot be written.
    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;

        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }

        std::fs::write(path, json).map_err(|e| e.to_string())?;
        info!("Saved heuristic params to {}", path.display());
        Ok(())
    }

    /// Validate that all values are within sane bounds.
    /// Returns a list of validation errors (empty = valid).
    #[must_use]
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();

        if self.eval_area_weight == 0
            && self.eval_health_weight == 0
            && self.eval_food_weight == 0
            && self.eval_length_weight == 0
        {
            errors.push("At least one eval weight must be > 0".into());
        }
        if self.search_time_pct == 0 || self.search_time_pct > 90 {
            errors.push("search_time_pct must be between 1 and 90".into());
        }
        if self.eval_food_contest_discount > 100 {
            errors.push("eval_food_contest_discount must be 0–100".into());
        }
        if self.health_threshold_balanced <= self.health_threshold_desperate {
            errors.push("health_threshold_balanced must be > health_threshold_desperate".into());
        }
        for (name, value) in [
            ("eval_desperate_food_mult", self.eval_desperate_food_mult),
            ("eval_healthy_area_mult", self.eval_healthy_area_mult),
            ("eval_healthy_length_mult", self.eval_healthy_length_mult),
        ] {
            if !(1..=10).contains(&value) {
                errors.push(format!("{name} must be between 1 and 10"));
            }
        }

        errors
    }
}

// ---------------------------------------------------------------------------
// Shared state
// ---------------------------------------------------------------------------

/// Async-friendly shared handle to the live heuristic parameters.
/// Readers (`get_move`) take a cheap `read()` lock; writers (`POST /standard/config`)
/// take an exclusive `write()` lock and persist to disk.
pub type SharedParams = Arc<RwLock<HeuristicParams>>;

/// Default params-file location, relative to [`fusion_core::data_dir()`].
pub const STANDARD_ENGINE_PARAMS_SUBPATH: &str = "engines/standard/params.json";
/// Older params-file locations, copied to the current path on first start.
/// `./data/engines/standard/params.json` was the default before it followed
/// the database directory.
const LEGACY_PARAMS_FILE_CANDIDATES: [&str; 3] = [
    "./data/engines/standard/params.json",
    "./data/params.json",
    "/data/params.json",
];

/// Resolve the params-file path from env vars with backward compatibility.
///
/// Lookup order:
/// 1. `STANDARD_ENGINE_PARAMS_FILE`
/// 2. `PARAMS_FILE` (legacy global name)
/// 3. [`STANDARD_ENGINE_PARAMS_SUBPATH`] inside [`fusion_core::data_dir()`]
///    (the directory of the `DATABASE_URL` SQLite file, else `./data`)
#[must_use]
pub fn params_file_path() -> String {
    std::env::var("STANDARD_ENGINE_PARAMS_FILE")
        .or_else(|_| std::env::var("PARAMS_FILE"))
        .unwrap_or_else(|_| {
            fusion_core::data_dir()
                .join(STANDARD_ENGINE_PARAMS_SUBPATH)
                .to_string_lossy()
                .into_owned()
        })
}

fn should_attempt_legacy_migration() -> bool {
    std::env::var("STANDARD_ENGINE_PARAMS_FILE").is_err() && std::env::var("PARAMS_FILE").is_err()
}

fn migrate_legacy_params_file(target_path: &Path) {
    if target_path.exists() {
        return;
    }

    for legacy in LEGACY_PARAMS_FILE_CANDIDATES {
        let legacy_path = Path::new(legacy);
        if legacy_path == target_path || !legacy_path.exists() {
            continue;
        }

        if let Some(parent) = target_path.parent()
            && let Err(e) = std::fs::create_dir_all(parent)
        {
            warn!(
                "Cannot create target params directory {} during migration: {e}",
                parent.display()
            );
            return;
        }

        // Copy rather than move: the legacy file may sit on a mounted volume
        // while the target does not, and moving it would lose it.
        match std::fs::copy(legacy_path, target_path) {
            Ok(_) => {
                info!(
                    "Copied standard engine params from {} to {}",
                    legacy_path.display(),
                    target_path.display()
                );
            }
            Err(e) => {
                warn!(
                    "Could not copy params file {} -> {}: {e}",
                    legacy_path.display(),
                    target_path.display()
                );
            }
        }
        return;
    }
}

/// Create the shared parameter store.
/// Tries to load from [`params_file_path`], falling back to `Default`.
/// If no file exists, persists the defaults immediately so they survive
/// the next redeploy without requiring a trainer push first.
#[must_use]
pub fn create_shared_params() -> SharedParams {
    let path = params_file_path();
    let path_buf = PathBuf::from(&path);
    if should_attempt_legacy_migration() {
        migrate_legacy_params_file(path_buf.as_path());
    }

    let params = HeuristicParams::load_from_file(path_buf.as_path()).unwrap_or_else(|| {
        info!("Using default heuristic parameters");
        let defaults = HeuristicParams::default();
        if let Err(e) = defaults.save_to_file(path_buf.as_path()) {
            warn!("Could not persist default params to {path}: {e}");
        }
        defaults
    });
    Arc::new(RwLock::new(params))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_file_without_new_fields_keeps_saved_values() {
        let saved = r#"{"eval_area_weight":17,"search_time_pct":40}"#;

        let params: HeuristicParams = serde_json::from_str(saved).unwrap();

        assert_eq!(params.eval_area_weight, 17);
        assert_eq!(params.search_time_pct, 40);
        assert_eq!(params.eval_desperate_food_mult, 3);
        assert_eq!(params.eval_healthy_area_mult, 2);
        assert_eq!(params.eval_healthy_length_mult, 2);
    }

    #[test]
    fn defaults_are_valid() {
        assert!(HeuristicParams::default().validate().is_empty());
    }

    #[test]
    fn out_of_range_multiplier_is_rejected() {
        let params = HeuristicParams {
            eval_healthy_area_mult: 0,
            ..HeuristicParams::default()
        };

        assert_eq!(params.validate().len(), 1);
    }
}
