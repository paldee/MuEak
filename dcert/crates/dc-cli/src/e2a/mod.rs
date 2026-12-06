//! E2-A (PLAN_A section 4): the frozen kill test of dcert-A on the holdout pair H -> h0, with calibration material from m2 -> m1 only.
//! Everything an E2-A run depends on is a constant here (hashed into prereg_e2a.json as code_sha256, mirrored in "params"); the runner refuses to
//! start when they differ. The E1 injector, panel, Q and design constants are reused unchanged from `crate::e1`.
pub mod arms;
pub mod episode;
pub mod runner;
pub mod score;

use crate::e1::inject::{Family, Spec};
use crate::e1::DATE;
use serde_json::{json, Value};

/// frontier (PLAN_A section 4): witness subsample sizes and extra-revision shares (percent of witness rows replaced by a real revised row)
pub const FRONTIER_M: [usize; 5] = [20, 50, 100, 300, 1000];
pub const FRONTIER_AMP_PCT: [u32; 3] = [0, 5, 20];
/// seeds of the frontier (a subset of E1's five seeds: the frontier costs 15 settings x |FRONTIER_SPECS| episodes per seed)
pub const FRONTIER_SEEDS: u64 = 5;
/// fixed injection list of the frontier: (family, columns, probe tag). Probes: scale on the two columns with the lowest non-zero share and swap on
/// the two most similar column pairs, ranked on the SEEN pair a -> b (PLAN_A section 0, before any E2-A data was opened).
pub const FRONTIER_SPECS: [(Family, &[&str]); 15] = [
    (Family::D1, &["energy_kcal_100g"]),
    (Family::D2, &["energy_kcal_100g"]),
    (Family::D2, &["calcium_100g"]),
    (Family::D2, &["vitamin_d_100g"]),
    (Family::D2, &["trans_fat_100g"]),
    (Family::D4, &["nutriscore_grade"]),
    (Family::D4, &["nova_group"]),
    (Family::D5, &["fat_100g"]),
    (Family::D5, &["nova_group"]),
    (Family::D6, &["fat_100g", "proteins_100g"]),
    (Family::D6, &["salt_100g", "sodium_100g"]),
    (Family::D6, &["trans_fat_100g", "vitamin_d_100g"]),
    (Family::D6, &["alcohol_100g", "vitamin_d_100g"]),
    (Family::D8, &["sugars_100g"]),
    (Family::D3, &[DATE]),
];
/// names of the probe specs (index into FRONTIER_SPECS)
pub const FRONTIER_PROBES: [usize; 4] = [3, 4, 11, 12];

pub fn frontier_specs(seed: u64) -> Vec<Spec> {
    FRONTIER_SPECS.iter().map(|(f, c)| Spec { family: *f, cols: c.iter().map(|s| s.to_string()).collect(), seed }).collect()
}

// ---- kill / claim thresholds (PLAN_A section 4; locked in text before any run)
pub const A2_MAX_ACTION_SHARE: f64 = 0.10;
pub const A3_COVERAGE_GAP_POINTS: f64 = 5.0;
pub const A5_COINCIDE_MIN: f64 = 0.80;
/// review fix: fewer wrong repairs by naive+guards than this on the in-algebra frontier = no (or too thin a) premise for the margin rule
pub const A5_MIN_GUARDS_WRONG: usize = 5;
/// review fix (question 3): dcert-A must keep this share of the exact repairs of naive+guards in frontier cells where no baseline arm is wrong
pub const A5_RETAIN_MIN: f64 = 0.80;
pub const A6_MIN_CELLS: u64 = 200;
pub const A6_PATTERN_COVERAGE: f64 = 0.70;
pub const A6_PRECISION: f64 = 0.80;
pub const A6_SAMPLE_PER_KIND: usize = 50;
pub const SHARDS: usize = 4;
/// Budget (review fix, 2026-11-19; DEVIATION E2A-D1: cap raised 2550 -> 3000 s by the owner, 2026-11-19, DECISIONS D-11). Owner rule: a job above 3 CPU-hours needs asking. The cap is per shard and cumulative over invocations, so the
/// whole chain is bounded by SHARDS x CAP_SECS = 12,000 s = 3.33 CPU-hours of job time (and 50 min of wall clock; owner-approved above 3 h); the remaining minutes cover
/// the last job of each shard (the cap is checked before a job starts), the build and the scorer.
pub const CAP_SECS: u64 = 3000;
/// E1-dcert (ablation arm, no claim attached) runs on the first seed only
pub const ABLATION_SEEDS: u64 = 1;
/// primary injection seeds (review fix: 4 of E1's 5 seeds = buckets 0, 2, 4, 6 and scale exponents 2, 3, -2, 3; the fifth seed is cut for the budget.
/// Null episodes and the frontier keep all 5 seeds)
pub const PRIMARY_SEEDS: u64 = 4;
/// full-width and ablation sets (review fix): the first FULL_PER_FAMILY specs of every family in the ordered list of seed 1 (all of them when a
/// family has fewer) = 48 specs. Measured on synthetic data a full-width job costs 4.7 primary jobs; 141 of them alone would be 1.6 CPU-hours.
pub const FULL_PER_FAMILY: usize = 4;
pub const PROJECT_AFTER_JOBS: usize = 40;
/// projection weights (cost of a job in units of a primary injection job; from the synthetic timing in reviews/FABLE_E2A_MEASA_REVIEW_2026-11-19.md)
pub const PROJ_W_FULL: f64 = 5.0;
pub const PROJ_W_ABL: f64 = 1.0;
pub const PROJ_W_FRONTIER: f64 = 0.2;
pub const PROJ_W_NULL: f64 = 30.0;

/// the full-width / ablation spec list (seed 1)
pub fn full_specs() -> Vec<Spec> {
    let mut seen = [0usize; 13];
    crate::e1::inject::specs_for_seed(1)
        .into_iter()
        .filter(|s| {
            let i = Family::ALL.iter().position(|f| *f == s.family).unwrap_or(0);
            seen[i] += 1;
            seen[i] <= FULL_PER_FAMILY
        })
        .collect()
}

pub fn params() -> Value {
    let p = dc_engine::dcert_a::Params::default();
    json!({
        "e1_design": crate::e1::params(),
        "dcert_a": p,
        "frontier": {"m": FRONTIER_M, "amp_pct": FRONTIER_AMP_PCT, "seeds": FRONTIER_SEEDS,
            "specs": FRONTIER_SPECS.iter().map(|(f, c)| json!([f.name(), c])).collect::<Vec<_>>(), "probes": FRONTIER_PROBES},
        "thresholds": {"a2_max_action_share": A2_MAX_ACTION_SHARE, "a3_gap_points": A3_COVERAGE_GAP_POINTS, "a5_coincide_min": A5_COINCIDE_MIN, "a5_min_guards_wrong": A5_MIN_GUARDS_WRONG, "a5_retain_min": A5_RETAIN_MIN,
            "a6_min_cells": A6_MIN_CELLS, "a6_pattern_coverage": A6_PATTERN_COVERAGE, "a6_precision": A6_PRECISION, "a6_sample_per_kind": A6_SAMPLE_PER_KIND, "ci_alpha": 0.05},
        "budget": {"shards": SHARDS, "cap_secs_per_shard": CAP_SECS, "cap_secs_all_shards": SHARDS as u64 * CAP_SECS, "ablation_seeds": ABLATION_SEEDS, "primary_seeds": PRIMARY_SEEDS, "full_per_family": FULL_PER_FAMILY,
            "full_specs": full_specs().iter().map(|s| s.id()).collect::<Vec<_>>(), "project_after_jobs": PROJECT_AFTER_JOBS,
            "w_full": PROJ_W_FULL, "w_abl": PROJ_W_ABL, "w_frontier": PROJ_W_FRONTIER, "w_null": PROJ_W_NULL},
    })
}
