//! E1 machinery on SYNTHETIC data only (never evidence): injection families, scoring hand-off, gates, naive explainer.
mod common;
use common::*;
use dc_cli::e1::eval::{run_inj, run_null, Ctx};
use dc_cli::e1::inject::{specs_for_seed, Family, Spec};
use dc_cli::e1::runner::*;
use dc_cli::e1::{score, synth};
use serde_json::{json, Value};

fn ctx(name: &str) -> Ctx {
    let d = tmp(name);
    let (a, b, h0) = synth::write_synth(&d.join("data"), 20000).unwrap();
    Ctx { work: d.join("work"), a, b, h0 }
}
fn spec(f: Family, cols: &[&str], seed: u64) -> Spec {
    Spec { family: f, cols: cols.iter().map(|s| s.to_string()).collect(), seed }
}
fn target(r: &Value, who: &str) -> String {
    r[who]["target"].as_str().unwrap().to_string()
}

#[test]
fn design_counts() {
    // 16 + 12 + 1 + 3 + 15 + 6 + 16 + 12 + 12 + 4*12 = 141 injection specs per seed
    assert_eq!(specs_for_seed(1).len(), 141);
    assert_eq!(plan(&["e0"]).len(), 60);
    assert_eq!(plan(&["null"]).len(), 5);
    assert_eq!(plan(&["inj"]).len(), 141 * 5);
    assert_eq!(plan(&["abl"]).len(), 141);
    assert_eq!(plan(&["full"]).len(), 141);
    let ids: std::collections::HashSet<String> = plan(&["e0", "null", "inj", "full", "abl"]).iter().map(|(_, j)| j.id()).collect();
    assert_eq!(ids.len(), 60 + 5 + 141 * 5 + 141 + 141, "job ids must be unique (resume key)");
}

#[test]
fn in_algebra_families_are_repaired_exactly_on_synthetic() {
    let c = ctx("e1_alg");
    for (f, cols, k) in [
        (Family::D2, vec!["fat_100g"], 1), // seed 1 -> k = +2
        (Family::D2, vec!["fat_100g"], 3), // seed 3 -> k = -2
        (Family::D3, vec!["created_date"], 1),
        (Family::D4, vec!["nutriscore_grade"], 1),
        (Family::D5, vec!["sugars_100g"], 1),
        (Family::D5, vec!["nutriscore_grade"], 1),
        (Family::D6, vec!["fat_100g", "proteins_100g"], 1),
        (Family::D8, vec!["salt_100g"], 1),
        (Family::D1, vec!["created_date"], 1),
    ] {
        let r = run_inj(&c, &spec(f, &cols, k), false, true).unwrap();
        assert!(!r["noop"].as_bool().unwrap(), "{:?} {:?}", f, cols);
        assert_eq!(target(&r, "dcert"), "REPAIR", "{} {:?}: {}", r["id"], cols, r["dcert"]["diag"]);
        assert_eq!(r["dcert"]["q_equal"], json!(true), "{}", r["id"]);
        assert_eq!(r["dcert"]["table_equal"], json!(true), "{}", r["id"]);
        let j = score::judge_block(&r, &r["dcert"]);
        assert!(j.covered && !j.wrong && !j.silent, "{}", r["id"]);
    }
}

#[test]
fn refusal_and_out_of_algebra_families() {
    let c = ctx("e1_ref");
    // D9 on a column read by Q: quarantined, never repaired; naive applies the 0.93 fit and is NOT exact
    let r = run_inj(&c, &spec(Family::D9, &["fat_100g"], 1), false, true).unwrap();
    assert_eq!(target(&r, "dcert"), "QUARANTINE");
    assert!(r["dcert"]["diag"][0].as_str().unwrap().contains("93/100"), "{}", r["dcert"]["diag"]);
    assert_eq!(target(&r, "naive"), "REPAIR");
    assert_eq!(r["naive"]["q_equal"], json!(false), "naive repair of a definition change must not reproduce the truth exactly");
    assert!(score::judge_block(&r, &r["naive"]).wrong);
    // D7 on a column read by Q: quarantined; on an unread column: pass, not silent
    let r = run_inj(&c, &spec(Family::D7, &["fat_100g"], 1), false, true).unwrap();
    assert_eq!(target(&r, "dcert"), "QUARANTINE");
    let r = run_inj(&c, &spec(Family::D7, &["iron_100g"], 1), false, true).unwrap();
    assert_eq!(target(&r, "dcert"), "PASS");
    assert!(!score::judge_block(&r, &r["dcert"]).silent);
    // out-of-algebra: never repaired
    for f in [Family::O1, Family::O2, Family::O3, Family::O4] {
        let r = run_inj(&c, &spec(f, &["fat_100g"], 1), false, true).unwrap();
        assert_ne!(target(&r, "dcert"), "REPAIR", "{}", r["id"]);
        assert!(!score::judge_block(&r, &r["dcert"]).silent, "{}", r["id"]);
    }
}

#[test]
fn ablation_no_envelope_and_null_episode() {
    let c = ctx("e1_null");
    let r = run_null(&c, 1).unwrap();
    assert_eq!(r["dcert_all"]["batch"], "PASS", "synthetic natural revisions are inside the calibrated envelope");
    assert_eq!(r["self_pair"]["batch"], "PASS");
    assert_ne!(r["ablate_all"]["no_envelope"]["batch"], "PASS", "without the envelope the 1% revisions of fat_100g must quarantine");
}

#[test]
fn gates_refuse_without_approval_and_without_freeze() {
    let d = tmp("e1_gates");
    let prereg = d.join("prereg_e1.json");
    std::fs::write(&prereg, json!({"status": "DRAFT", "params": dc_cli::e1::params(), "code_sha256": {}}).to_string()).unwrap();
    let approval = d.join("results").join("APPROVED_e1");
    let _ = std::fs::remove_file(&approval);
    let g = Gate { root: &d, prereg: &prereg, approval: &approval, data: &d };
    assert_eq!(gates(&g).0, EXIT_NO_APPROVAL);
    std::fs::create_dir_all(approval.parent().unwrap()).unwrap();
    std::fs::write(&approval, "").unwrap(); // test-local file in a temp dir; the real approval file is the owner's
    assert_eq!(gates(&g).0, EXIT_NOT_FROZEN, "DRAFT must be refused");
    std::fs::write(&prereg, json!({"status": "FROZEN x", "params": {"naive_tau": 0.5}, "code_sha256": {}}).to_string()).unwrap();
    assert_eq!(gates(&g).0, EXIT_NOT_FROZEN, "params mismatch must be refused");
    std::fs::write(&prereg, json!({"status": "FROZEN x", "params": dc_cli::e1::params(), "code_sha256": {"Cargo.toml": "00"}}).to_string()).unwrap();
    assert_eq!(gates(&g).0, EXIT_NOT_FROZEN, "hash mismatch must be refused");
}

#[test]
fn chain_is_resumable_and_scoring_is_incomplete_until_everything_ran() {
    let c = ctx("e1_chain");
    let jsonl = c.work.join("episodes.jsonl");
    let _ = std::fs::remove_file(&jsonl);
    let cfg = RunCfg { jsonl: jsonl.clone(), cap_secs: 3600, max_jobs: Some(1), phases: vec!["null".into()], shard: None };
    assert_eq!(run_chain(&c, &cfg).unwrap(), EXIT_PARTIAL); // one job per call: partial, rerun resumes
    let n1 = score::read_jsonl(&jsonl).unwrap().len();
    assert_eq!(n1, 1);
    assert_eq!(run_chain(&c, &cfg).unwrap(), EXIT_PARTIAL);
    assert!(score::read_jsonl(&jsonl).unwrap().len() == n1 + 1, "rerun resumes, never repeats a finished job id");
    let ids: Vec<String> = score::read_jsonl(&jsonl).unwrap().iter().map(|r| r["id"].as_str().unwrap().to_string()).collect();
    let uniq: std::collections::HashSet<&String> = ids.iter().collect();
    assert_eq!(ids.len(), uniq.len());
    let v = score::score(&score::read_jsonl(&jsonl).unwrap(), None);
    assert_eq!(v["label"], "INCOMPLETE");
}

#[test]
fn e0_job_records_naive_and_qq_control_inputs() {
    let d = tmp("e1_e0");
    let r = dc_cli::e1::eval::run_e0(&d, 1, dc_gen::Scenario::D9).unwrap();
    assert_eq!(r["ok"], json!(true));
    assert_eq!(r["naive_wrong_repair"], json!(true), "naive explainer auto-applies the 0.93 fit: not the truth");
    assert_eq!(r["qq_flag"], json!(true));
    let r = dc_cli::e1::eval::run_e0(&d, 1, dc_gen::Scenario::H1).unwrap();
    assert_eq!(r["qq_flag"], json!(true), "an unpaired QQ fit flags the real +8% as well: it cannot separate drift from real change");
}

#[test]
fn full_width_arm_and_second_naive_arm_are_recorded() {
    let c = ctx("e1_full");
    let r = dc_cli::e1::eval::run_inj_ex(&c, &spec(Family::D2, &["fat_100g"], 1), false, true, true).unwrap();
    assert_eq!(r["kind"], "inj_full");
    assert_eq!(r["panel_cols"].as_array().unwrap().len(), 34, "key + all 33 scored columns");
    assert_eq!(target(&r, "dcert"), "REPAIR", "{}", r["dcert"]["diag"]);
    assert_eq!(r["dcert"]["q_equal"], json!(true));
    assert!(r["naive_t01"]["target"].is_string() && r["dcert"]["target_stats"][0]["rho"].is_number());
}

#[test]
fn cap_is_cumulative_across_resumes() {
    let c = ctx("e1_cap");
    let jsonl = c.work.join("episodes.jsonl");
    std::fs::create_dir_all(&c.work).unwrap();
    // a finished job that already used the whole budget: the next invocation must stop before starting anything
    std::fs::write(&jsonl, json!({"kind": "null", "id": "null|s1", "seed": 1, "job_secs": 100.0}).to_string() + "\n").unwrap();
    let cfg = RunCfg { jsonl: jsonl.clone(), cap_secs: 100, max_jobs: None, phases: vec!["null".into()], shard: None };
    assert_eq!(run_chain(&c, &cfg).unwrap(), EXIT_STOP);
    assert_eq!(score::read_jsonl(&jsonl).unwrap().len(), 1, "nothing was started");
}

#[test]
fn shards_partition_the_plan_and_never_repeat_a_job() {
    let c = ctx("e1_shard");
    let dir = c.work.join("res");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // shard 1 of 5 of the null phase = exactly one job (null|s2); a second invocation has nothing left
    let cfg = RunCfg { jsonl: dir.join("episodes.s1of5.jsonl"), cap_secs: 3600, max_jobs: None, phases: vec!["null".into()], shard: Some((1, 5)) };
    assert_eq!(run_chain(&c, &cfg).unwrap(), EXIT_DONE);
    assert_eq!(run_chain(&c, &cfg).unwrap(), EXIT_DONE);
    let all = read_all(&dir).unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0]["id"], "null|s2");
    // a differently sharded invocation sees the finished id in the other file and does not repeat it
    let cfg2 = RunCfg { jsonl: dir.join("episodes.jsonl"), cap_secs: 3600, max_jobs: Some(0), phases: vec!["null".into()], shard: None };
    assert_eq!(run_chain(&c, &cfg2).unwrap(), EXIT_PARTIAL);
    assert_eq!(read_all(&dir).unwrap().len(), 1);
}
