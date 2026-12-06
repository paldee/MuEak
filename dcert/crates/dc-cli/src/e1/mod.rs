//! E1 (milestone M2): real-data evaluation of `dcert`. Everything an E1 run depends on is a constant here (hashed into the prereg as code_sha256)
//! and is mirrored in `prereg_e1.json` -> "params"; the runner refuses to start when they differ.
pub mod eval;
pub mod inject;
pub mod runner;
pub mod score;
pub mod sha256;
pub mod synth;

use serde_json::{json, Value};

// ---- columns (names after scripts/e1_prep_off.py)
pub const NUTRIENTS: [&str; 24] = [
    "energy_kcal_100g", "energy_kj_100g", "fat_100g", "saturated_fat_100g", "trans_fat_100g", "cholesterol_100g", "carbohydrates_100g", "sugars_100g",
    "fiber_100g", "proteins_100g", "salt_100g", "sodium_100g", "calcium_100g", "iron_100g", "vitamin_c_100g", "vitamin_a_100g", "potassium_100g",
    "alcohol_100g", "monounsaturated_fat_100g", "polyunsaturated_fat_100g", "starch_100g", "polyols_100g", "vitamin_d_100g", "magnesium_100g",
];
pub const COUNTS: [&str; 5] = ["ingredients_n", "additives_n", "scans_n", "unique_scans_n", "nutriscore_score"];
pub const CATS: [&str; 3] = ["nutriscore_grade", "nova_group", "environmental_score_grade"];
pub const DATE: &str = "created_date";
pub const KEY: &str = "code";
/// registered downstream queries Q (3 group-by sums) and the columns they read
pub const Q_SQL: &str = "select nutriscore_grade g, sum(energy_kcal_100g) e, sum(fat_100g) f, count(*) n from batch group by 1;\n\
select nova_group g, sum(sugars_100g) s, sum(proteins_100g) p from batch group by 1;\n\
select year(created_date) y, sum(salt_100g) s, sum(carbohydrates_100g) c from batch group by 1;\n";
pub const Q_READ: [&str; 9] = ["nutriscore_grade", "nova_group", "created_date", "energy_kcal_100g", "fat_100g", "sugars_100g", "proteins_100g", "salt_100g", "carbohydrates_100g"];
/// columns that receive injections (12 numeric: 6 read by Q + 6 unread; 3 categorical; 1 date)
pub const INJ_NUM: [&str; 12] = ["energy_kcal_100g", "fat_100g", "sugars_100g", "proteins_100g", "salt_100g", "carbohydrates_100g", "saturated_fat_100g", "fiber_100g", "sodium_100g", "calcium_100g", "iron_100g", "ingredients_n"];
pub const SWAP_PAIRS: [(&str, &str); 6] = [
    ("fat_100g", "proteins_100g"), ("sugars_100g", "carbohydrates_100g"), ("salt_100g", "sodium_100g"),
    ("saturated_fat_100g", "fiber_100g"), ("calcium_100g", "iron_100g"), ("energy_kcal_100g", "energy_kj_100g"),
];
pub fn all_scored() -> Vec<String> {
    NUTRIENTS.iter().chain(COUNTS.iter()).chain(CATS.iter()).chain([DATE].iter()).map(|s| s.to_string()).collect()
}

// ---- design constants
pub const SEEDS: u64 = 5;
pub const ABLATION_SEEDS: u64 = 1; // review R-09: descriptive arm, cut from 3 seeds to fit the 2 h cap (measured job cost, DECISIONS D-07)
pub const SCALE_K_BY_SEED: [i32; 5] = [2, 3, -2, 3, 2];
pub const NAIVE_TAU: f64 = 0.05;
/// second naive arm (review R-03): KILL-5 fires if EITHER arm is safe and within 5 points
pub const NAIVE_TAU_SENS: f64 = 0.01;
/// full-width arm (review R-04): every injection spec of seeds 1..=FULL_WIDTH_SEEDS is re-run on all 33 columns; safety kills apply to it
pub const FULL_WIDTH_SEEDS: u64 = 1;
/// PASS-1 needs at least this many non-no-op in-algebra positives, else "underpowered"
pub const MIN_IN_ALGEBRA_N: usize = 200;
/// instrument validity: every null episode must have at least this share of witnesses with a changed last_modified_t (else there are no real revisions to act as hard negatives)
pub const MIN_TOUCHED_SHARE: f64 = 0.005;
/// E0 scenarios whose unrepaired report is wrong by > 1% (e0/RESULTS_TABLES.md): the like-for-like KILL-6 comparator set
pub const E0_REPORT_WRONG: [&str; 6] = ["D1_rename", "D2_unit_satang", "D3_ce_to_be", "D4_status_remap", "D8_rename_unit", "D9_gross_to_net"];
/// projection weights (cost of one job in units of a primary injection job)
pub const PROJ_W_ABL: f64 = 3.0;
pub const PROJ_W_FULL: f64 = 5.0;
/// number of parallel shard processes started by scripts/run_e1.sh (AGENTS.md: <= 4 processes)
pub const SHARDS: usize = 4;
pub const M_MIN: u64 = 100;
pub const NULL_BUCKETS_PER_SEED: i64 = 2;
pub const INJ_BUCKETS_PER_SEED: i64 = 1;
pub const CONTEXT_COLUMNS: usize = 5;
pub const SILENT_REL: f64 = 0.01;
pub const CAP_SECS: u64 = 7200;
pub const PROJECT_AFTER_JOBS: usize = 30;
pub const QQ_FLAG_LOG: f64 = 0.02;
pub const POWER_M: u64 = 299;
pub const E0_BEST_SUITE_SILENT_WRONG: f64 = 1.0 / 9.0;
pub const GEN_TOTAL_COLS_MIN: usize = 30;

pub fn params() -> Value {
    let mut v = json!({
        "nutrients": NUTRIENTS, "counts": COUNTS, "cats": CATS, "date": DATE, "key": KEY, "q_sql": Q_SQL, "q_read": Q_READ,
        "inj_num": INJ_NUM, "inj_cat": CATS, "inj_date": DATE, "swap_pairs": SWAP_PAIRS.iter().map(|p| json!([p.0, p.1])).collect::<Vec<_>>(),
        "seeds": SEEDS, "ablation_seeds": ABLATION_SEEDS, "scale_k_by_seed": SCALE_K_BY_SEED, "naive_tau": NAIVE_TAU, "m_min": M_MIN,
        "null_buckets_per_seed": NULL_BUCKETS_PER_SEED, "inj_buckets_per_seed": INJ_BUCKETS_PER_SEED, "context_columns": CONTEXT_COLUMNS,
        "silent_rel": SILENT_REL, "cap_secs": CAP_SECS, "project_after_jobs": PROJECT_AFTER_JOBS, "qq_flag_log": QQ_FLAG_LOG, "power_m": POWER_M,
        "e0_best_suite_silent_wrong": E0_BEST_SUITE_SILENT_WRONG, "gen_total_cols_min": GEN_TOTAL_COLS_MIN,
        "families": ["D1","D2","D3","D4","D5","D6","D7","D8","D9","O1","O2","O3","O4"],
        "thresholds": {"kill3_false_quarantine": 0.25, "kill4_oa_repaired": 0.01, "pass1_coverage": 0.70, "pass2_e0": 60, "pass3_columns": 30, "pass4_false_quarantine": 0.10, "kill5_coverage_gap_points": 5.0, "ci_alpha": 0.05},
        "ablations": ["no_envelope", "no_coverage", "no_uniqueness", "no_replay"],
    });
    // review additions (R-03, R-04, R-06, R-08)
    v["review"] = json!({
        "naive_tau_sens": NAIVE_TAU_SENS, "full_width_seeds": FULL_WIDTH_SEEDS, "min_in_algebra_n": MIN_IN_ALGEBRA_N, "min_touched_share": MIN_TOUCHED_SHARE,
        "e0_report_wrong": E0_REPORT_WRONG, "proj_w_abl": PROJ_W_ABL, "proj_w_full": PROJ_W_FULL, "shards": SHARDS,
    });
    v
}
