//! MEAS-A machinery on SYNTHETIC data only: runner gates, per-pair audit, blind sample, claim lines.
mod common;
use common::*;
use dc_cli::meas::*;
use dc_io::Db;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// six snapshots (m2, m1, h0, a, b, c) = t 0..5. mode: "silent" = ~2% of records get a precision change per transition with NO version field moving;
/// "declared" = same changes but last_updated_t moves with them; "none" = no changes at all.
fn write(dir: &Path, mode: &str) -> PathBuf {
    write_n(dir, mode, 110_000)
}
/// "scans" = the data column never changes, only the usage-statistics counter `scans_n` moves on 10% of the records per transition, no clock moving
fn write_n(dir: &Path, mode: &str, rows: i64) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let db = Db::open_mem().unwrap();
    for (t, (_, file)) in DATA_FILES.iter().enumerate() {
        let changed = |t: usize| format!("(i % 50 = {} AND {t} >= 1)", t.saturating_sub(1));
        let a = if mode == "none" || mode == "scans" { "CAST(i AS DOUBLE)".to_string() } else { format!("CAST(i AS DOUBLE) + CASE WHEN i % 50 < {t} THEN 0.0004 ELSE 0.0 END") };
        let lu = if mode == "declared" { format!("100 + CASE WHEN i % 50 < {t} THEN {t} ELSE 0 END") } else { "100".to_string() };
        let _ = changed;
        let sc = if mode == "scans" { format!("CASE WHEN i % 10 < {t} THEN {t} ELSE 0 END") } else { "0".to_string() };
        db.exec(&format!(
            "COPY (SELECT 'k' || CAST(i AS VARCHAR) AS code, CASE WHEN i % 97 = 0 THEN {t} ELSE 1 END AS last_modified_t, 1 AS rev, {lu} AS last_updated_t, {a} AS a, CAST(i % 40 AS BIGINT) AS n, 'x' AS s, CAST(i % 7 + {sc} AS BIGINT) AS scans_n FROM range({rows}) tt(i)) TO '{}' (FORMAT PARQUET)",
            dir.join(file).display()
        ))
        .unwrap();
    }
    dir.to_path_buf()
}
fn run_all(data: &Path) -> Vec<Value> {
    PAIRS.iter().map(|p| run_pair(data, p.0).unwrap()).collect()
}

#[test]
fn the_runner_never_names_the_holdout() {
    let src = include_str!("../src/meas/mod.rs").to_string() + include_str!("../src/bin/dcert_meas.rs");
    assert!(!src.contains("8a2ab9ba"), "holdout revision must not appear in the MEAS-A runner");
    assert!(!DATA_FILES.iter().any(|d| d.1.contains("8a2ab9ba")));
    assert!(!PAIRS.iter().any(|p| p.1.contains("8a2ab9ba") || p.2.contains("8a2ab9ba")));
    assert_eq!(PAIRS.len(), 4);
}

#[test]
fn silent_changes_are_positive_u2_equals_u1_and_claim_is_supported_with_good_labels() {
    let d = write(&tmp("meas_silent"), "silent");
    let recs = run_all(&d);
    let (blind, key) = make_sample(&recs);
    for c in blind["cells"].as_array().unwrap() {
        assert!(c.as_object().unwrap().keys().all(|k| ["id", "column", "column_type", "old", "new"].contains(&k.as_str())), "blind cells carry no label, pair or clock");
    }
    // every changed cell is a precision change
    assert!(key["kinds"].as_object().unwrap().values().all(|v| v["kind"] == "precision_change"));
    let labels: serde_json::Map<String, Value> = key["kinds"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v["kind"].clone())).collect();
    let v = score(&recs, Some(&json!({"labels": labels})), Some(&key));
    assert_eq!(v["pooled"]["positive_pairs"], json!(4), "{v}");
    assert_eq!(v["pooled"]["u2_over_u1"], json!(1.0));
    assert_eq!(v["lines"]["M1_anecdote"]["fired"], json!(false));
    assert_eq!(v["lines"]["M2_declared_by_other_version_fields"]["fired"], json!(false));
    assert_eq!(v["lines"]["N1_null_fill_only"]["fired"], json!(false));
    assert_eq!(v["claim_a"], json!("SUPPORTED-RECURRENT"), "{v}");
    // two positive pairs only: the label says sporadic
    let mut two = recs.clone();
    for r in two.iter_mut().filter(|r| r["id"] == "m2->m1" || r["id"] == "b->c") {
        for f in r["report"]["fields"].as_array_mut().unwrap() {
            f["u1"] = json!(0);
        }
    }
    assert_eq!(score(&two, Some(&json!({"labels": labels})), Some(&key))["claim_a"], json!("SUPPORTED-SPORADIC"));
    // wrong labels kill the detector line
    let bad: serde_json::Map<String, Value> = labels.iter().map(|(k, _)| (k.clone(), json!("other"))).collect();
    assert_eq!(score(&recs, Some(&json!({"labels": bad})), Some(&key))["claim_a"], json!("KILLED-M3-detector"));
    // no adjudication yet
    assert_eq!(score(&recs, None, None)["claim_a"], json!("INCOMPLETE-ADJUDICATION"));
}

#[test]
fn changes_declared_by_last_updated_t_remove_the_strong_form() {
    let d = write(&tmp("meas_declared"), "declared");
    let v = score(&run_all(&d), None, None);
    assert_eq!(v["pooled"]["u2_cells_positive_pairs"], json!(0));
    assert_eq!(v["lines"]["M2_declared_by_other_version_fields"]["fired"], json!(true));
    assert_eq!(v["claim_a"], json!("WEAK-FORM-ONLY-M2"), "{v}");
}

#[test]
fn no_changes_means_anecdote() {
    let d = write(&tmp("meas_none"), "none");
    let v = score(&run_all(&d), None, None);
    assert_eq!(v["pooled"]["positive_pairs"], json!(0));
    assert_eq!(v["claim_a"], json!("KILLED-M1-anecdote"));
}

#[test]
fn scan_counters_alone_never_make_a_pair_positive() {
    // review fix: a refresh of usage statistics is reported per field but is not undeclared reprocessing of the data
    let d = write(&tmp("meas_scans"), "scans");
    let recs = run_all(&d);
    let v = score(&recs, None, None);
    assert_eq!(v["pooled"]["positive_pairs"], json!(0), "{v}");
    assert_eq!(v["pooled"]["u1_cells_all_pairs"], json!(0));
    assert_eq!(v["claim_a"], json!("KILLED-M1-anecdote"));
    let f = v["pairs"][0]["fields"].as_array().unwrap().iter().find(|f| f["column"] == "scans_n").expect("scans_n is still reported").clone();
    assert!(f["u1"].as_u64().unwrap() > 10_000 && f["usage_statistic_excluded_from_all_lines"] == json!(true) && f["positive"] == json!(false), "{f}");
    let (blind, _) = make_sample(&recs);
    assert!(blind["cells"].as_array().unwrap().is_empty(), "statistics fields are not sampled");
}

#[test]
fn a_small_overlap_is_an_invalid_pair_not_a_positive_one() {
    let d = write_n(&tmp("meas_small"), "silent", 20_000);
    let v = score(&run_all(&d), None, None);
    assert_eq!(v["pooled"]["positive_pairs"], json!(0), "{v}");
    assert_eq!(v["claim_a"], json!("INVALID-PAIR"));
}

#[test]
fn the_strong_form_needs_silent_cells_outside_the_discovery_pair() {
    let d = write(&tmp("meas_disc"), "silent");
    let mut recs = run_all(&d);
    // pretend every pair except a -> b had all its changes declared by another version field
    for r in recs.iter_mut().filter(|r| r["id"] != "a->b") {
        r["report"]["u2_cells"] = json!(0);
    }
    let v = score(&recs, None, None);
    assert!(v["pooled"]["u2_over_u1"].as_f64().unwrap() >= 0.2 && v["pooled"]["u2_cells_positive_pairs"].as_u64().unwrap() >= 200, "{v}");
    assert_eq!(v["lines"]["M2_declared_by_other_version_fields"]["fired"], json!(true));
    assert_eq!(v["claim_a"], json!("WEAK-FORM-ONLY-M2"));
}

#[test]
fn the_blind_sample_names_integer_categories_and_ships_the_written_rule() {
    let d = write(&tmp("meas_rule"), "silent");
    let (blind, _) = make_sample(&run_all(&d));
    assert!(blind["instructions"].as_str().unwrap().contains("Apply the first definition that fits"));
    assert_eq!(blind["taxonomy"].as_array().unwrap().len(), 7);
    let cfg = dc_engine::audit::AuditCfg::off("code");
    assert_eq!(dc_engine::audit::blind_column_type(&cfg, "nova_group", "Int"), "IntCategory");
    assert_eq!(dc_engine::audit::blind_column_type(&cfg, "ingredients_n", "Int"), "Int");
}

#[test]
fn partial_run_is_incomplete() {
    let d = write(&tmp("meas_partial"), "silent");
    let v = score(&[run_pair(&d, "m2->m1").unwrap()], None, None);
    assert_eq!(v["claim_a"], json!("INCOMPLETE"));
}

#[test]
fn gates_refuse_without_approval_or_freeze() {
    let dir = tmp("meas_gates");
    let prereg = dir.join("p.json");
    let approval = dir.join("APPROVED_meas_a");
    let _ = std::fs::remove_file(&approval);
    let data = dir.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let mut hashes = serde_json::Map::new();
    for (name, file) in DATA_FILES {
        std::fs::write(data.join(file), name).unwrap();
        hashes.insert(name.into(), json!(dc_cli::e1::sha256::sha256_file(&data.join(file)).unwrap()));
    }
    std::fs::write(dir.join("code.txt"), "x").unwrap();
    let frozen = json!({"status": "FROZEN t", "params": params(), "code_sha256": {"code.txt": dc_cli::e1::sha256::sha256_file(&dir.join("code.txt")).unwrap()}, "data_sha256": hashes});
    std::fs::write(&prereg, frozen.to_string()).unwrap();
    let g = || gates(&Gate { root: &dir, prereg: &prereg, approval: &approval, data: &data });
    assert_eq!(g().0, EXIT_NO_APPROVAL);
    std::fs::write(&approval, "").unwrap();
    assert_eq!(g().0, 0, "{}", g().1);
    let mut p = frozen.clone();
    p["status"] = json!("DRAFT");
    std::fs::write(&prereg, p.to_string()).unwrap();
    assert_eq!(g().0, EXIT_NOT_FROZEN);
    let mut p = frozen.clone();
    p["params"]["u2_min_ratio"] = json!(0.0);
    std::fs::write(&prereg, p.to_string()).unwrap();
    assert_eq!(g().0, EXIT_NOT_FROZEN);
    let mut p = frozen.clone();
    p["data_sha256"]["off_c"] = json!("0".repeat(64));
    std::fs::write(&prereg, p.to_string()).unwrap();
    assert_eq!(g().0, EXIT_NOT_FROZEN);
}
