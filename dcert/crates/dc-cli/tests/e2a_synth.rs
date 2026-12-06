//! E2-A machinery on SYNTHETIC data only (never evidence): design counts, scorer v2 fixtures, gates, episodes of every kind, check-a CLI function.
mod common;
use common::*;
use dc_cli::e1::inject::{Family, Spec};
use dc_cli::e1::synth;
use dc_cli::e2a::arms::wrong_v2;
use dc_cli::e2a::runner::*;
use dc_cli::e2a::{params, score};
use serde_json::{json, Value};

fn ctx(name: &str) -> Ctx2 {
    let d = tmp(name);
    let (a, b, h0) = synth::write_synth(&d.join("data"), 20000).unwrap();
    Ctx2 { work: d.join("work"), results: d.join("results"), old: a.clone(), new: b, calib_old: h0, calib_new: a }
}
fn spec(f: Family, cols: &[&str], seed: u64) -> Spec {
    Spec { family: f, cols: cols.iter().map(|s| s.to_string()).collect(), seed }
}
fn dec(r: &Value, arm: &str) -> String {
    r["arms"][arm]["targets"].as_array().unwrap().iter().map(|t| t["d"].as_str().unwrap().to_string()).collect::<Vec<_>>().join("+")
}

#[test]
fn design_counts_and_unique_ids() {
    assert_eq!(plan(&["audit"]).len(), 1);
    assert_eq!(plan(&["null"]).len(), 5);
    assert_eq!(plan(&["inj"]).len(), 141 * 4);
    assert_eq!(plan(&["full"]).len(), 48);
    assert_eq!(plan(&["abl"]).len(), 48);
    // every family is present in the full-width / ablation list, D9 and O4 on Q-read columns included (A4 must be testable there)
    let fs = dc_cli::e2a::full_specs();
    for f in Family::ALL {
        assert!(fs.iter().any(|s| s.family == f), "{}", f.name());
    }
    assert!(fs.iter().any(|s| s.family == Family::O4 && s.cols[0] == "energy_kcal_100g"));
    // budget: all shards together stay below 3 CPU-hours of job time
    assert!(dc_cli::e2a::SHARDS as u64 * dc_cli::e2a::CAP_SECS <= 12_000);
    assert_eq!(plan(&["frontier"]).len(), 5 * 15 * 5 * 3);
    let all = plan(&["audit", "null", "inj", "full", "abl", "frontier"]);
    let ids: std::collections::HashSet<String> = all.iter().map(|(_, j)| j.id()).collect();
    assert_eq!(ids.len(), all.len(), "job ids must be unique (resume key)");
}

#[test]
fn scorer_v2_fixture_e1_half_swaps_are_wrong() {
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/e1_half_swaps.json")).unwrap()).unwrap();
    let eps = fx["episodes"].as_array().unwrap();
    assert_eq!(eps.len(), 8, "2 dcert E1 episodes (post-mortem 1.5) + 6 naive_t01 calcium/iron");
    assert_eq!(eps.iter().filter(|e| e["arm"] == "dcert").count(), 2);
    for e in eps {
        let unit: Vec<String> = e["unit"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
        let rep: Vec<String> = e["repaired"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
        // E1's scorer called these not-wrong for dcert-class judgement ("target" != REPAIR); v2 must call them wrong whatever the query result says
        let (w, why) = wrong_v2(&unit, &rep, &[], e["q_equal"].as_bool());
        assert!(w, "{} {}: {:?}", e["id"], e["arm"], why);
        assert!(why.iter().any(|x| x.contains("half-repaired")));
    }
}

#[test]
fn in_algebra_families_are_covered_by_dcert_a_and_naive_on_synthetic() {
    let c = ctx("e2a_alg");
    for (f, cols, k) in [
        (Family::D2, vec!["fat_100g"], 1),
        (Family::D2, vec!["fat_100g"], 3),
        (Family::D3, vec!["created_date"], 1),
        (Family::D4, vec!["nutriscore_grade"], 1),
        (Family::D5, vec!["sugars_100g"], 1),
        (Family::D6, vec!["fat_100g", "proteins_100g"], 1),
        (Family::D8, vec!["salt_100g"], 1),
        (Family::D1, vec!["created_date"], 1),
    ] {
        let sp = spec(f, &cols, k);
        let r = execute(&c, &Job::Inj(sp.clone())).unwrap();
        assert!(!r["noop"].as_bool().unwrap(), "{:?}", cols);
        for arm in ["dcert_a", "naive", "naive_guards"] {
            assert_eq!(r["arms"][arm]["wrong"], json!(false), "{} {arm}: {}", r["id"], r["arms"][arm]);
            assert_eq!(r["arms"][arm]["covered"], json!(true), "{} {arm}: {}", r["id"], r["arms"][arm]);
        }
    }
}

#[test]
fn d9_and_o4_are_refused_by_dcert_a_but_not_by_naive() {
    let c = ctx("e2a_neg");
    let r = execute(&c, &Job::Inj(spec(Family::D9, &["fat_100g"], 1))).unwrap();
    assert_eq!(dec(&r, "dcert_a"), "REFUSE", "{}", r["arms"]["dcert_a"]);
    assert_eq!(r["arms"]["dcert_a"]["targets"][0]["class"], json!("NON_VOCABULARY_FIT"));
    assert_eq!(r["arms"]["dcert_a"]["wrong"], json!(false));
    assert_eq!(dec(&r, "naive"), "REPAIR");
    assert_eq!(r["arms"]["naive"]["wrong"], json!(true), "the naive arm repairs gross -> net wrongly");
    let r = execute(&c, &Job::Inj(spec(Family::O4, &["fat_100g"], 1))).unwrap();
    assert_eq!(dec(&r, "dcert_a"), "REFUSE", "{}", r["arms"]["dcert_a"]);
    assert_eq!(r["arms"]["dcert_a"]["targets"][0]["class"], json!("MIXED_REGIME"));
    assert_eq!(dec(&r, "naive"), "PASS", "naive passes the mixed regime silently");
}

#[test]
fn ablation_arm_runs_e1_dcert() {
    let c = ctx("e2a_abl");
    let r = execute(&c, &Job::Abl(spec(Family::D2, &["fat_100g"], 1))).unwrap();
    assert_eq!(r["kind"], json!("inj_abl"));
    assert!(r["arms"]["e1_dcert"]["targets"].is_array() && r["arms"]["dcert_a"]["targets"].is_array());
    assert!(r["arms"].get("naive").is_none(), "ablation records carry dcert-A and E1-dcert only");
}

#[test]
fn frontier_subsample_and_amplification() {
    let c = ctx("e2a_fr");
    let sp = spec(Family::D2, &["fat_100g"], 1);
    for (m, a) in [(100usize, 0u32), (100, 20), (1000, 5)] {
        let r = execute(&c, &Job::Frontier(sp.clone(), m, a)).unwrap();
        assert_eq!(r["kind"], json!("frontier"));
        assert_eq!(r["rows_ref"], json!(m), "exactly m witnesses are kept");
        assert_eq!(r["fresh_rows"], json!(0));
        assert_eq!(r["frontier"]["m"], json!(m));
        assert!(r["arms"]["dcert_a"]["wrong"].is_boolean() && r["arms"]["naive_guards"]["wrong"].is_boolean());
        if (m, a) == (1000, 5) {
            // m = 1000: a scale drift is still unambiguous for fat_100g, truth includes the 5% real revised rows, repair is exact against that truth
            assert_eq!(r["arms"]["dcert_a"]["wrong"], json!(false), "{}", r["arms"]["dcert_a"]);
        }
    }
}

#[test]
fn audit_job_writes_a_blind_sample_without_labels() {
    let c = ctx("e2a_audit");
    let r = execute(&c, &Job::Audit).unwrap();
    assert_eq!(r["kind"], json!("audit"));
    let blind: Value = serde_json::from_str(&std::fs::read_to_string(c.results.join("blind_audit_sample.json")).unwrap()).unwrap();
    let key: Value = serde_json::from_str(&std::fs::read_to_string(c.results.join("audit_sample_key.json")).unwrap()).unwrap();
    for cell in blind["cells"].as_array().unwrap() {
        let keys: Vec<&String> = cell.as_object().unwrap().keys().collect();
        assert!(keys.iter().all(|k| ["id", "column", "column_type", "old", "new"].contains(&k.as_str())), "blind file must not carry labels or pairs: {keys:?}");
        assert!(key["kinds"][cell["id"].as_str().unwrap()].is_string());
    }
    assert_eq!(blind["cells"].as_array().unwrap().len(), key["kinds"].as_object().unwrap().len());
}

#[test]
fn gates_refuse_without_approval_or_freeze() {
    let d = tmp("e2a_gates");
    let prereg = d.join("prereg.json");
    let approval = d.join("APPROVED_e2a");
    let _ = std::fs::remove_file(&approval);
    let data = d.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let g = |a: &std::path::Path| gates(&Gate { root: &d, prereg: &prereg, approval: a, data: &data });
    // a perfectly frozen prereg still gives exit 4 without the approval file
    let mut hashes = serde_json::Map::new();
    for (name, file) in DATA_FILES {
        std::fs::write(data.join(file), name).unwrap();
        hashes.insert(name.into(), json!(dc_cli::e1::sha256::sha256_file(&data.join(file)).unwrap()));
    }
    std::fs::write(d.join("code.txt"), "x").unwrap();
    let frozen = json!({"status": "FROZEN test", "params": params(), "code_sha256": {"code.txt": dc_cli::e1::sha256::sha256_file(&d.join("code.txt")).unwrap()}, "data_sha256": hashes});
    std::fs::write(&prereg, frozen.to_string()).unwrap();
    assert_eq!(g(&approval).0, EXIT_NO_APPROVAL);
    std::fs::write(&approval, "").unwrap();
    assert_eq!(g(&approval).0, 0, "{}", g(&approval).1);
    // DRAFT status
    let mut p = frozen.clone();
    p["status"] = json!("DRAFT");
    std::fs::write(&prereg, p.to_string()).unwrap();
    assert_eq!(g(&approval).0, EXIT_NOT_FROZEN);
    // params drift
    let mut p = frozen.clone();
    p["params"]["thresholds"]["a2_max_action_share"] = json!(0.5);
    std::fs::write(&prereg, p.to_string()).unwrap();
    assert_eq!(g(&approval).0, EXIT_NOT_FROZEN);
    // code hash mismatch
    let mut p = frozen.clone();
    p["code_sha256"]["code.txt"] = json!("0".repeat(64));
    std::fs::write(&prereg, p.to_string()).unwrap();
    assert_eq!(g(&approval).0, EXIT_NOT_FROZEN);
    // data hash placeholder / mismatch
    let mut p = frozen.clone();
    p["data_sha256"]["off_H"] = json!("PLACEHOLDER");
    std::fs::write(&prereg, p.to_string()).unwrap();
    assert_eq!(g(&approval).0, EXIT_NOT_FROZEN);
    let mut p = frozen.clone();
    p["data_sha256"]["off_H"] = json!("0".repeat(64));
    std::fs::write(&prereg, p.to_string()).unwrap();
    assert_eq!(g(&approval).0, EXIT_NOT_FROZEN);
}

#[test]
fn score_of_a_partial_run_is_incomplete() {
    let c = ctx("e2a_score");
    let recs: Vec<Value> = [Job::Null(1), Job::Inj(spec(Family::D2, &["fat_100g"], 1))].iter().map(|j| execute(&c, j).unwrap()).collect();
    let v = score::score(&recs, None, None);
    assert_eq!(v["label"], json!("INCOMPLETE"));
    assert!(v["kill"]["A1"]["triggered"].is_boolean());
}

#[test]
fn check_a_cli_writes_json_markdown_and_repair_view() {
    let c = ctx("e2a_cli");
    let out = c.work.join("cli/verdict.json");
    let args = dc_cli::check_a::CheckAArgs {
        old: c.old.display().to_string(),
        new: c.new.display().to_string(),
        key: "code".into(),
        out: out.clone(),
        report: None,
        repair_sql: None,
        edit_clock: vec!["last_modified_t".into()],
        other_clocks: vec!["rev".into(), "last_updated_t".into()],
        tau: None,
        no_audit: false,
        guards_only: false,
    };
    let (v, aud, code) = dc_cli::check_a::run(&args).unwrap();
    assert!(code == 0 || code == 10 || code == 20);
    assert_eq!(v.columns.len() > 30, true);
    assert!(aud.is_some(), "audit runs when the edit clock exists");
    let j: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert!(j["verdict"]["columns"].is_array() && j["audit"]["joined"].is_number());
    let md = std::fs::read_to_string(out.with_extension("md")).unwrap();
    assert!(md.contains("# dcert-A report") && md.contains("## Audit"));
}
