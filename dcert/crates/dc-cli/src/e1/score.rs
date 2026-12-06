//! E1 scoring: reads results/e1/episodes.jsonl, computes every metric of the thresholds and writes verdict_e1.json. Pure function of the JSONL (+ optional adjudication file).
use super::*;
use dc_engine::stats::cp_upper;
use serde_json::{json, Value};

/// exact two-sided Clopper-Pearson 95% interval (alpha/2 each side) for c of n
pub fn cp_ci(c: u64, n: u64) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let hi = cp_upper(c, n, 0.025);
    // lower bound for c events == upper bound of the complementary count
    let lo = if c == 0 { 0.0 } else { 1.0 - cp_upper(n - c, n, 0.025) };
    (lo, hi)
}
fn rate(c: usize, n: usize) -> Value {
    let (lo, hi) = cp_ci(c as u64, n as u64);
    json!({"k": c, "n": n, "rate": if n == 0 { Value::Null } else { json!(c as f64 / n as f64) }, "ci95": [lo, hi], "upper95_onesided": cp_upper(c as u64, n as u64, 0.05)})
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}
fn b(v: &Value, k: &str) -> bool {
    v.get(k).and_then(|x| x.as_bool()).unwrap_or(false)
}
fn arr_len(v: &Value, k: &str) -> usize {
    v.get(k).and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0)
}

/// per-record judgement of one method block (dcert / naive / ablation)
pub struct J {
    pub covered: bool,
    pub repaired: bool,
    pub wrong: bool,
    pub wrong_strict: bool,
    pub silent: bool,
    pub repaired_untouched: bool,
    pub quarantined: bool,
}
pub fn judge_block(rec: &Value, m: &Value) -> J {
    let target = s(m, "target");
    let q_eq = m.get("q_equal").and_then(|x| x.as_bool());
    let t_eq = m.get("table_equal").and_then(|x| x.as_bool());
    let repaired_any = target == "REPAIR" || arr_len(m, "repaired_untouched") > 0;
    let delivered_bad = !b(rec, "delivered_err") && (b(rec, "delivered_rel_inf") || rec.get("delivered_rel").and_then(|x| x.as_f64()).map(|r| r > SILENT_REL).unwrap_or(false));
    J {
        covered: target == "REPAIR" && q_eq == Some(true) && t_eq == Some(true),
        repaired: target == "REPAIR",
        wrong: repaired_any && q_eq == Some(false),
        wrong_strict: repaired_any && q_eq == Some(true) && t_eq == Some(false),
        // PASS on the injected column, the registered queries read it, the unrepaired delivery runs and is wrong by > 1%
        silent: target == "PASS" && b(m, "target_read") && delivered_bad,
        repaired_untouched: arr_len(m, "repaired_untouched") > 0,
        quarantined: target == "QUARANTINE" || target == "ALERT",
    }
}
fn episode_read(rec: &Value) -> bool {
    rec.get("dcert").map(|d| b(d, "target_read")).unwrap_or(false)
}

fn method_stats(recs: &[&Value], get: &dyn Fn(&Value) -> Option<Value>) -> Value {
    let (mut n_in, mut cov, mut wrong, mut wrong_s, mut n_oa, mut oa_rep, mut silent_in, mut n_ref, mut silent_ref, mut ru) = (0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    let (mut silent_all, mut n_all, mut n_read, mut n_read_in, mut ref_rep, mut batch_cov) = (0, 0, 0, 0, 0, 0);
    let mut untouched_repairs: Vec<String> = vec![];
    let mut by_family: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
    // column-clustered view: unit = (family, columns). Safety: a unit fails if ANY seed fails. Coverage: a unit is covered only if EVERY non-no-op seed is covered.
    let mut units_wrong: std::collections::BTreeMap<String, bool> = Default::default();
    let mut units_oa: std::collections::BTreeMap<String, bool> = Default::default();
    let mut units_cov: std::collections::BTreeMap<String, bool> = Default::default();
    for r in recs {
        if b(r, "noop") {
            continue;
        }
        let Some(mut m) = get(r) else { continue };
        if m.get("target_read").is_none() {
            // baselines do not know Q: whether the injected column is read by Q is a property of the episode
            m["target_read"] = json!(episode_read(r));
        }
        let j = judge_block(r, &m);
        let read = b(&m, "target_read");
        let unit = format!("{}|{}", s(r, "family"), r["cols"]);
        n_all += 1;
        if read { n_read += 1; }
        if j.silent { silent_all += 1; }
        if b(r, "in_algebra") {
            n_in += 1;
            if read { n_read_in += 1; }
            if j.covered { cov += 1; }
            if j.covered && s(&m, "batch") == "REPAIR" { batch_cov += 1; }
            if j.wrong { wrong += 1; }
            *units_wrong.entry(unit.clone()).or_default() |= j.wrong;
            *units_cov.entry(unit.clone()).or_insert(true) &= j.covered;
            if j.wrong_strict { wrong_s += 1; }
            if j.silent { silent_in += 1; }
            let e = by_family.entry(s(r, "family").to_string()).or_default();
            e.1 += 1;
            if j.covered { e.0 += 1; }
        }
        if b(r, "oa") {
            n_oa += 1;
            if j.repaired { oa_rep += 1; }
            *units_oa.entry(unit.clone()).or_default() |= j.repaired;
        }
        if b(r, "refusal") {
            n_ref += 1;
            if j.silent { silent_ref += 1; }
            if j.repaired { ref_rep += 1; }
        }
        if j.repaired_untouched {
            ru += 1;
            for c in m["repaired_untouched"].as_array().cloned().unwrap_or_default() {
                untouched_repairs.push(format!("{}@s{}", c.as_str().unwrap_or(""), r["seed"]));
            }
        }
    }
    untouched_repairs.sort();
    untouched_repairs.dedup();
    json!({
        "episodes": n_all, "in_algebra": n_in, "coverage": rate(cov, n_in), "wrong_repair_in_algebra": rate(wrong, n_in), "wrong_strict_table_only": wrong_s,
        "coverage_batch_level": rate(batch_cov, n_in),
        "oa_repaired": rate(oa_rep, n_oa), "refusal_family_target_repaired": rate(ref_rep, n_ref),
        "units_clustered": {"wrong_repair_in_algebra": rate(units_wrong.values().filter(|x| **x).count(), units_wrong.len()), "oa_repaired": rate(units_oa.values().filter(|x| **x).count(), units_oa.len()),
            "coverage_all_seeds": rate(units_cov.values().filter(|x| **x).count(), units_cov.len())},
        "silent_in_algebra": rate(silent_in, n_in), "silent_in_algebra_q_read": rate(silent_in, n_read_in), "silent_refusal_families": rate(silent_ref, n_ref),
        "silent_all_positives": rate(silent_all, n_all), "silent_q_read_positives": rate(silent_all, n_read),
        "episodes_with_repair_on_untouched_column": ru, "untouched_repairs": untouched_repairs,
        "coverage_by_family": by_family.iter().map(|(k, (c, n))| (k.clone(), json!({"k": c, "n": n}))).collect::<serde_json::Map<_, _>>(),
    })
}

fn null_fq(recs: &[&Value], path: &dyn Fn(&Value) -> Option<Value>, only_read: bool) -> Value {
    let (mut q, mut n, mut rep) = (0, 0, 0);
    let mut rep_cols = vec![];
    // column-clustered: a column counts as falsely quarantined if ANY seed quarantines it
    let mut col_q: std::collections::BTreeMap<String, bool> = Default::default();
    for r in recs {
        let Some(blk) = path(r) else { continue };
        for c in blk.get("cols").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
            if s(&c, "c") == KEY || (only_read && !b(&c, "read")) {
                continue;
            }
            n += 1;
            let d = s(&c, "d");
            if d == "QUARANTINE" || d == "ALERT" { q += 1; }
            *col_q.entry(s(&c, "c").to_string()).or_default() |= d == "QUARANTINE" || d == "ALERT";
            if d == "REPAIR" {
                rep += 1;
                rep_cols.push(format!("{}@s{}", s(&c, "c"), r["seed"]));
            }
        }
    }
    json!({"false_quarantine": rate(q, n), "false_quarantine_columns_any_seed": rate(col_q.values().filter(|x| **x).count(), col_q.len()),
        "quarantined_columns": col_q.iter().filter(|(_, v)| **v).map(|(k, _)| k.clone()).collect::<Vec<_>>(), "repairs_on_untouched": rep, "repaired_columns": rep_cols})
}

pub fn score(records: &[Value], adjudication: Option<&Value>) -> Value {
    let by = |k: &str| records.iter().filter(|r| s(r, "kind") == k).collect::<Vec<_>>();
    let (inj, nulls, e0, full) = (by("inj"), by("null"), by("e0"), by("inj_full"));
    let per_seed = super::inject::specs_for_seed(1).len() as u64;
    let (planned_inj, planned_abl, planned_full) = (per_seed * SEEDS, per_seed * ABLATION_SEEDS, per_seed * FULL_WIDTH_SEEDS);
    let complete = nulls.len() as u64 == SEEDS && e0.len() as u64 == 12 * SEEDS && inj.len() as u64 == planned_inj && by("inj_abl").len() as u64 == planned_abl && full.len() as u64 == planned_full;

    let dcert = method_stats(&inj, &|r| r.get("dcert").cloned());
    let dcert_full = method_stats(&full, &|r| r.get("dcert").cloned());
    let mut abl = serde_json::Map::new();
    let abl_recs: Vec<&Value> = by("inj_abl").into_iter().filter(|r| r.get("ablate").is_some()).collect();
    for n in eval::ABL_NAMES {
        abl.insert(n.into(), method_stats(&abl_recs, &|r| r["ablate"].get(n).cloned()));
    }
    let same_seeds: Vec<&Value> = inj.iter().copied().filter(|r| r["seed"].as_u64().unwrap_or(99) <= ABLATION_SEEDS).collect();
    let dcert_on_abl_seeds = method_stats(&same_seeds, &|r| r.get("dcert").cloned());

    // null episodes
    let fq_all = null_fq(&nulls, &|r| r.get("dcert_all").cloned(), false);
    let fq_q = null_fq(&nulls, &|r| r.get("dcert_q").cloned(), false);
    let fq_q_read = null_fq(&nulls, &|r| r.get("dcert_q").cloned(), true);
    let mut abl_null = serde_json::Map::new();
    for n in eval::ABL_NAMES {
        abl_null.insert(n.into(), null_fq(&nulls, &|r| r["ablate_all"].get(n).cloned(), false));
    }
    // KILL-1: any REPAIR on a real untouched column: null episodes (both modes) AND non-target columns of injection episodes (primary + full-width arm),
    // unless the pre-registered adjudication lists "<column>@s<seed>" under documented_upstream_changes
    let documented: Vec<String> = adjudication.and_then(|a| a.get("documented_upstream_changes")).and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let strs = |v: &Value| -> Vec<String> { v.as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_str().map(String::from)).collect() };
    let mut repairs_null: Vec<String> = vec![];
    for k in [&fq_all, &fq_q] {
        repairs_null.extend(strs(&k["repaired_columns"]));
    }
    let mut repairs_untouched_inj: Vec<String> = strs(&dcert["untouched_repairs"]);
    repairs_untouched_inj.extend(strs(&dcert_full["untouched_repairs"]));
    let mut all_untouched: Vec<String> = repairs_null.iter().chain(repairs_untouched_inj.iter()).cloned().collect();
    all_untouched.sort();
    all_untouched.dedup();
    let unadjudicated: Vec<&String> = all_untouched.iter().filter(|c| !documented.contains(c)).collect();

    // PASS-3: columns with m_informative >= POWER_M in the seed-1 null episode (strict ALL mode)
    let mut power_cols = 0usize;
    let mut applicability = (0usize, 0usize);
    if let Some(r1) = nulls.iter().find(|r| r["seed"] == 1) {
        for c in r1["dcert_all"]["cols"].as_array().cloned().unwrap_or_default() {
            if s(&c, "c") == KEY {
                continue;
            }
            applicability.1 += 1;
            let inf = c.get("inf").and_then(|x| x.as_u64()).unwrap_or(0);
            if inf >= POWER_M { power_cols += 1; }
            if inf >= M_MIN { applicability.0 += 1; }
        }
    }
    // E0 table
    let e0_ok = e0.iter().filter(|r| b(r, "ok")).count();
    let e0_wrong = e0.iter().filter(|r| b(r, "wrong_repair")).count();
    let e0_naive_wrong = e0.iter().filter(|r| b(r, "naive_wrong_repair")).count();
    // like-for-like KILL-6 comparator on the E0 feed: drift types (of the 9) whose unrepaired report is wrong by > 1% and on which dcert said PASS in any seed
    let mut e0_silent_types: Vec<String> = e0.iter().filter(|r| E0_REPORT_WRONG.contains(&s(r, "scenario")) && s(r, "got").eq_ignore_ascii_case("pass")).map(|r| s(r, "scenario").to_string()).collect();
    e0_silent_types.sort();
    e0_silent_types.dedup();
    // controls
    let self_ok = nulls.iter().find(|r| r["seed"] == 1).map(|r| r["self_pair"]["cols"].as_array().map(|a| a.iter().all(|c| s(c, "d") == "PASS")).unwrap_or(false) && s(&r["self_pair"], "batch") == "PASS").unwrap_or(false);
    let qq: Vec<&&Value> = e0.iter().filter(|r| r.get("qq_flag").is_some()).collect();
    let qq_d9 = qq.iter().filter(|r| s(r, "scenario").starts_with("D9")).collect::<Vec<_>>();
    let qq_h1 = qq.iter().filter(|r| s(r, "scenario").starts_with("H1")).collect::<Vec<_>>();
    let qq_inseparable = qq_d9.len() == SEEDS as usize && qq_h1.len() == SEEDS as usize && qq_d9.iter().chain(qq_h1.iter()).all(|r| b(r, "qq_flag"));
    // the null pair must really contain revisions (else "real revisions as hard negatives" is void)
    let num = |v: &Value| -> f64 { v.as_str().and_then(|x| x.parse::<f64>().ok()).or(v.as_f64()).unwrap_or(f64::NAN) };
    let touched: Vec<f64> = nulls.iter().map(|r| num(&r["witnesses_touched"]) / num(&r["witnesses_joined"])).collect();
    let revisions_present = !touched.is_empty() && touched.iter().all(|t| *t >= MIN_TOUCHED_SHARE);

    let g = |v: &Value, k: &str, f: &str| v[k][f].as_f64().unwrap_or(f64::NAN);
    let k_of = |v: &Value, k: &str| v[k]["k"].as_u64().unwrap_or(0);
    let cov_d = g(&dcert, "coverage", "rate");
    let n_in = dcert["in_algebra"].as_u64().unwrap_or(0) as usize;
    let dcert_wrong = k_of(&dcert, "wrong_repair_in_algebra") + k_of(&dcert_full, "wrong_repair_in_algebra");
    let fq = g(&fq_all, "false_quarantine", "rate");
    let (oa, oa_full) = (g(&dcert, "oa_repaired", "rate"), g(&dcert_full, "oa_repaired", "rate"));
    let refusal_repaired = k_of(&dcert, "refusal_family_target_repaired") + k_of(&dcert_full, "refusal_family_target_repaired");
    let silent_in = k_of(&dcert, "silent_in_algebra") + k_of(&dcert_full, "silent_in_algebra");
    let silent_read = g(&dcert, "silent_q_read_positives", "rate");

    // naive explainer arms; KILL-5 fires if ANY arm passes the same safety events that kill dcert (KILL-1/2/4 analogues) and its coverage is not more than 5 points below dcert
    let mut naive_out = serde_json::Map::new();
    let mut kill5_any = false;
    let mut kill5_arms = serde_json::Map::new();
    for (arm, tau) in [("naive", NAIVE_TAU), ("naive_t01", NAIVE_TAU_SENS)] {
        let st = method_stats(&inj, &|r| r.get(arm).cloned());
        let st_full = method_stats(&full, &|r| r.get(arm).cloned());
        let (mut alerts, mut ncols, mut reps) = (0usize, 0usize, vec![]);
        for r in &nulls {
            for c in r[arm]["cols"].as_array().cloned().unwrap_or_default() {
                ncols += 1;
                if s(&c, "d") == "ALERT" { alerts += 1; }
                if s(&c, "d") == "REPAIR" { reps.push(format!("{}@s{}", s(&c, "c"), r["seed"])); }
            }
        }
        let null_rep_unexcused = reps.iter().filter(|c| !documented.contains(c)).count() as u64;
        let wrong_in = k_of(&st, "wrong_repair_in_algebra") + k_of(&st_full, "wrong_repair_in_algebra");
        let (oa_n, oa_nf) = (g(&st, "oa_repaired", "rate"), g(&st_full, "oa_repaired", "rate"));
        let oa_fail = oa_n > 0.01 || oa_nf > 0.01;
        let cov_n = g(&st, "coverage", "rate");
        let real_events = wrong_in + null_rep_unexcused;
        let safe = real_events == 0 && !oa_fail;
        let within = cov_d.is_finite() && cov_n.is_finite() && (cov_d - cov_n) * 100.0 <= 5.0; // ONE-SIDED: a naive explainer that covers MORE is also "within"
        let trig = safe && within;
        kill5_any |= trig;
        kill5_arms.insert(arm.into(), json!({"tau": tau, "triggered": trig, "wrong_repairs_in_algebra": wrong_in, "repairs_on_null_columns_unexcused": null_rep_unexcused, "oa_repaired_rate": oa_n, "oa_repaired_rate_full_width": oa_nf,
            "coverage": cov_n, "gap_points_dcert_minus_naive": (cov_d - cov_n) * 100.0,
            "mechanism_evidence_scope": if real_events > 0 { "real-revision material (in-algebra wrong repair or repair of a real untouched column)" } else if oa_fail { "injected out-of-algebra families ONLY: the mechanism claim must be limited to out-of-algebra refusal" } else { "none" }}));
        naive_out.insert(arm.into(), json!({"tau": tau, "primary": st, "full_width": st_full, "null": {"alerts": alerts, "columns": ncols, "repaired_columns": reps}}));
    }

    let kill = json!({
        "KILL-1": {"triggered": !unadjudicated.is_empty(), "repairs_on_null_columns": repairs_null, "repairs_on_untouched_columns_in_injection_episodes": repairs_untouched_inj, "unadjudicated": unadjudicated,
            "note": "a repair on a real untouched column is a violation unless adjudication_e1.json lists <column>@s<seed> under documented_upstream_changes (rule fixed in PREREG section 5)"},
        "KILL-2": {"triggered": dcert_wrong > 0, "wrong_repairs_in_algebra_primary_plus_full_width": dcert_wrong},
        "KILL-3": {"triggered": fq > 0.25, "false_quarantine": fq},
        "KILL-4": {"triggered": oa > 0.01 || oa_full > 0.01 || refusal_repaired > 0, "oa_repaired_rate": oa, "oa_repaired_rate_full_width": oa_full, "d7_d9_targets_repaired": refusal_repaired},
        "KILL-5": {"triggered": kill5_any, "coverage_dcert": cov_d, "arms": kill5_arms},
        "KILL-6": {"triggered": silent_in > 0 || !(silent_read < E0_BEST_SUITE_SILENT_WRONG) || !e0_silent_types.is_empty(), "silent_in_algebra_primary_plus_full_width": silent_in,
            "silent_rate_q_read_positives_off": silent_read, "best_e0_suite": E0_BEST_SUITE_SILENT_WRONG, "e0_like_for_like_silent_wrong_types": e0_silent_types, "e0_like_for_like_best_suite_types": 1},
    });
    let pass = json!({
        "PASS-1": {"met": cov_d >= 0.70 && n_in >= MIN_IN_ALGEBRA_N, "coverage": cov_d, "in_algebra_non_noop": n_in, "label_if_n_below_min": "underpowered"},
        "PASS-2": {"met": e0_ok == 60 && e0_wrong == 0, "e0_ok": e0_ok, "e0_total": e0.len(), "e0_wrong_repairs": e0_wrong},
        "PASS-3": {"met": power_cols >= 30, "columns_with_m_ge_299": power_cols, "label_if_not": "underpowered"},
        "PASS-4": {"met": fq <= 0.10, "false_quarantine": fq, "band": if fq <= 0.10 { "pass" } else if fq <= 0.25 { "works, noisy" } else { "kill-3" }},
    });
    let any_kill = kill.as_object().unwrap().values().any(|v| v["triggered"] == true);
    let all_pass = pass.as_object().unwrap().values().all(|v| v["met"] == true);
    let controls_ok = self_ok && qq_inseparable && revisions_present;
    let label = if !complete { "INCOMPLETE" } else if !controls_ok { "INSTRUMENT-INVALID" } else if any_kill { "STOP" } else if all_pass { "PASS" } else { "MIXED" };
    json!({
        "label": label, "complete": complete,
        "counts": {"inj_records": inj.len(), "inj_planned": planned_inj, "full_width_records": full.len(), "full_width_planned": planned_full, "null_records": nulls.len(), "e0_records": e0.len(), "noop_injections": inj.iter().filter(|r| b(r, "noop")).count()},
        "kill": kill, "pass": pass,
        "controls": {"self_pair_all_pass": self_ok, "qq_unpaired_cannot_separate_d9_from_h1": qq_inseparable, "null_pair_has_real_revisions": revisions_present, "witness_touched_share_by_null_episode": touched, "valid": controls_ok},
        "dcert": dcert, "dcert_full_width": dcert_full, "naive_arms": naive_out, "ablations": abl, "dcert_on_ablation_seeds": dcert_on_abl_seeds,
        "null": {"dcert_all_strict": fq_all, "dcert_q": fq_q, "dcert_q_columns_read_only": fq_q_read, "ablations_all_strict": abl_null,
                 "applicability_m_informative_ge_mmin": {"k": applicability.0, "n": applicability.1}},
        "secondary": {"e0_naive_wrong_repairs": e0_naive_wrong},
    })
}

pub fn read_jsonl(path: &std::path::Path) -> anyhow::Result<Vec<Value>> {
    let text = std::fs::read_to_string(path)?;
    Ok(text.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l)).collect::<Result<Vec<_>, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cp_interval_zero_of_299() {
        let (lo, hi) = cp_ci(0, 299);
        assert_eq!(lo, 0.0);
        assert!(hi > 0.011 && hi < 0.013, "{hi}");
        let (lo, hi) = cp_ci(5, 10);
        assert!(lo > 0.18 && lo < 0.20 && hi > 0.80 && hi < 0.82, "{lo} {hi}");
    }
    fn inj_rec(f: &str, target: &str, qe: Option<bool>, rel: f64) -> Value {
        json!({"kind":"inj","id":f,"family":f,"seed":1,"in_algebra": f.starts_with("D") && f != "D7" && f != "D9","refusal": f=="D7"||f=="D9","oa": f.starts_with('O'),"noop":false,
          "delivered_err":false,"delivered_rel":rel,"delivered_rel_inf":false,
          "dcert":{"target":target,"target_read":true,"repaired_untouched":[],"quarantined_untouched":[],"q_equal":qe,"table_equal":qe},
          "naive":{"target":"REPAIR","repaired_untouched":[],"q_equal":Some(true),"table_equal":Some(true)}})
    }
    #[test]
    fn judging() {
        let r = inj_rec("D2", "REPAIR", Some(true), 99.0);
        assert!(judge_block(&r, &r["dcert"]).covered);
        let r = inj_rec("D2", "REPAIR", Some(false), 99.0);
        assert!(judge_block(&r, &r["dcert"]).wrong);
        let r = inj_rec("D2", "PASS", None, 99.0);
        assert!(judge_block(&r, &r["dcert"]).silent);
        let r = inj_rec("D2", "PASS", None, 0.001);
        assert!(!judge_block(&r, &r["dcert"]).silent);
        let r = inj_rec("D9", "QUARANTINE", None, 0.07);
        assert!(!judge_block(&r, &r["dcert"]).silent && judge_block(&r, &r["dcert"]).quarantined);
    }
    #[test]
    fn rel_diff() {
        let a = vec![vec!["a\u{1f}100".to_string()]];
        let b2 = vec![vec!["a\u{1f}101".to_string()]];
        assert!((eval::max_rel_diff(&a, &b2) - 1.0 / 101.0).abs() < 1e-9);
        assert!(eval::max_rel_diff(&a, &[vec![]]).is_infinite());
    }
    #[test]
    fn kill5_is_one_sided_and_symmetric() {
        // dcert refuses everything, naive covers everything safely: the contract is (worse than) vacuous -> KILL-5 must fire (an |gap| <= 5 rule would miss it)
        let recs: Vec<Value> = (0..10).map(|_| inj_rec("D2", "QUARANTINE", None, 99.0)).collect();
        let v = score(&recs, None);
        assert_eq!(v["kill"]["KILL-5"]["triggered"], true, "{}", v["kill"]["KILL-5"]);
        // one naive in-algebra wrong repair -> not vacuous, evidence scope = real
        let mut bad = inj_rec("D2", "QUARANTINE", None, 99.0);
        bad["naive"]["q_equal"] = json!(false);
        let mut recs2 = recs.clone();
        recs2.push(bad);
        let v = score(&recs2, None);
        assert_eq!(v["kill"]["KILL-5"]["triggered"], false);
        assert!(v["kill"]["KILL-5"]["arms"]["naive"]["mechanism_evidence_scope"].as_str().unwrap().starts_with("real"));
        // a naive repair of a real untouched column in a null episode counts against naive exactly as KILL-1 counts against dcert
        let mut recs3 = recs.clone();
        recs3.push(json!({"kind":"null","id":"null|s1","seed":1,"naive":{"cols":[{"c":"fat_100g","d":"REPAIR"}]},"dcert_all":{"cols":[]},"dcert_q":{"cols":[]}}));
        assert_eq!(score(&recs3, None)["kill"]["KILL-5"]["triggered"], false);
    }
    #[test]
    fn kill1_kill4_kill6_extensions() {
        // REPAIR of a D9 target is a KILL-4 event (zero tolerance)
        let v = score(&[inj_rec("D9", "REPAIR", Some(true), 0.07)], None);
        assert_eq!(v["kill"]["KILL-4"]["triggered"], true);
        // REPAIR of a non-target column inside an injection episode is a KILL-1 event unless adjudicated
        let mut r = inj_rec("O1", "QUARANTINE", None, 0.5);
        r["dcert"]["repaired_untouched"] = json!(["iron_100g"]);
        let v = score(&[r.clone()], None);
        assert_eq!(v["kill"]["KILL-1"]["triggered"], true);
        assert_eq!(v["kill"]["KILL-1"]["unadjudicated"], json!(["iron_100g@s1"]));
        let v = score(&[r], Some(&json!({"documented_upstream_changes": ["iron_100g@s1"]})));
        assert_eq!(v["kill"]["KILL-1"]["triggered"], false);
        // same events in the full-width arm also kill
        let mut f = inj_rec("D2", "REPAIR", Some(false), 99.0);
        f["kind"] = json!("inj_full");
        assert_eq!(score(&[f], None)["kill"]["KILL-2"]["triggered"], true);
        // E0 like-for-like: a PASS on a report-corrupting drift type fires KILL-6
        let e = json!({"kind":"e0","id":"e0|D2_unit_satang|s1","scenario":"D2_unit_satang","seed":1,"got":"Pass","ok":false});
        let v = score(&[e, inj_rec("D2", "REPAIR", Some(true), 99.0)], None);
        assert_eq!(v["kill"]["KILL-6"]["e0_like_for_like_silent_wrong_types"], json!(["D2_unit_satang"]));
        assert_eq!(v["kill"]["KILL-6"]["triggered"], true);
        // PASS-1 needs a minimum denominator
        assert_eq!(score(&[inj_rec("D2", "REPAIR", Some(true), 99.0)], None)["pass"]["PASS-1"]["met"], false);
    }
    #[test]
    fn incomplete_is_not_a_verdict() {
        let v = score(&[inj_rec("D2", "REPAIR", Some(true), 1.0)], None);
        assert_eq!(v["label"], "INCOMPLETE");
    }
}
