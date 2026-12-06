//! E2-A scoring: a pure function of the episode records (+ optional adjudication of the audit sample). Verdict = PASS-A / STOP-A / INCOMPLETE;
//! kill lines A1-A4 decide the product, claim lines A5-A6 only remove claims (PLAN_A section 4).
use super::*;
use crate::e1::score::cp_ci;
use crate::e1::SILENT_REL;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const ARMS: [&str; 4] = ["dcert_a", "naive", "naive_t01", "naive_guards"];

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}
fn b(v: &Value, k: &str) -> bool {
    v.get(k).and_then(|x| x.as_bool()).unwrap_or(false)
}
fn rate(k: usize, n: usize) -> Value {
    let (lo, hi) = cp_ci(k as u64, n as u64);
    json!({"k": k, "n": n, "rate": if n == 0 { Value::Null } else { json!(k as f64 / n as f64) }, "ci95": [lo, hi]})
}
fn arm<'a>(r: &'a Value, name: &str) -> Option<&'a Value> {
    r.get("arms").and_then(|a| a.get(name))
}
fn targets_all(a: &Value, d: &str) -> bool {
    let t = a["targets"].as_array().cloned().unwrap_or_default();
    !t.is_empty() && t.iter().all(|x| s(x, "d") == d)
}
fn targets_any(a: &Value, d: &str) -> bool {
    a["targets"].as_array().cloned().unwrap_or_default().iter().any(|x| s(x, "d") == d)
}
fn delivered_bad(r: &Value) -> bool {
    !b(r, "delivered_err") && (b(r, "delivered_rel_inf") || r.get("delivered_rel").and_then(|x| x.as_f64()).map(|x| x > SILENT_REL).unwrap_or(false))
}

/// per-arm statistics over a set of injection-type records
pub fn arm_stats(recs: &[&Value], name: &str) -> Value {
    let (mut n, mut wrong, mut n_in, mut cov, mut rep, mut untouched_act, mut d9, mut n_d9, mut oa_rep, mut n_oa) = (0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    let mut wrong_ids: Vec<String> = vec![];
    let mut fam: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut classes: BTreeMap<String, usize> = BTreeMap::new();
    for r in recs {
        if b(r, "noop") {
            continue;
        }
        let Some(a) = arm(r, name) else { continue };
        n += 1;
        if b(a, "wrong") {
            wrong += 1;
            wrong_ids.push(format!("{}", s(r, "id")));
        }
        if !a["repaired"].as_array().map(|x| x.is_empty()).unwrap_or(true) {
            rep += 1;
        }
        if !a["untouched_nonpass"].as_array().map(|x| x.is_empty()).unwrap_or(true) {
            untouched_act += 1;
        }
        for t in a["targets"].as_array().cloned().unwrap_or_default() {
            if s(&t, "d") == "REFUSE" {
                *classes.entry(s(&t, "class").to_string()).or_default() += 1;
            }
        }
        if b(r, "in_algebra") {
            n_in += 1;
            let c = b(a, "covered");
            if c {
                cov += 1;
            }
            let e = fam.entry(s(r, "family").to_string()).or_default();
            e.1 += 1;
            if c {
                e.0 += 1;
            }
        }
        if s(r, "family") == "D9_gross_to_net" {
            n_d9 += 1;
            if targets_any(a, "REPAIR") {
                d9 += 1;
            }
        }
        if b(r, "oa") {
            n_oa += 1;
            if targets_any(a, "REPAIR") {
                oa_rep += 1;
            }
        }
    }
    wrong_ids.truncate(25);
    json!({
        "episodes": n, "wrong_repair": rate(wrong, n), "wrong_ids_first25": wrong_ids, "in_algebra": n_in, "coverage": rate(cov, n_in), "episodes_with_any_repair": rep,
        "episodes_with_action_on_untouched_column": untouched_act, "d9_targets_repaired": rate(d9, n_d9), "oa_targets_repaired": rate(oa_rep, n_oa),
        "coverage_by_family": fam.iter().map(|(k, (c, n))| (k.clone(), json!({"k": c, "n": n}))).collect::<serde_json::Map<_, _>>(),
        "target_refusal_classes": classes,
    })
}

fn null_stats(nulls: &[&Value], name: &str) -> Value {
    let (mut n, mut act, mut rep, mut wrong_eps) = (0, 0, 0, 0);
    let mut col_any: BTreeMap<String, bool> = BTreeMap::new();
    let mut classes: BTreeMap<String, usize> = BTreeMap::new();
    let mut acted: Vec<String> = vec![];
    for r in nulls {
        let Some(a) = arm(r, name) else { continue };
        if b(a, "wrong") {
            wrong_eps += 1;
        }
        for c in a["cols"].as_array().cloned().unwrap_or_default() {
            if s(&c, "c") == crate::e1::KEY {
                continue;
            }
            n += 1;
            let d = s(&c, "d");
            let acted_on = d != "PASS";
            if acted_on {
                act += 1;
                acted.push(format!("{}@s{}:{}{}", s(&c, "c"), r["seed"], d, if s(&c, "class").is_empty() { String::new() } else { format!("/{}", s(&c, "class")) }));
                if d == "REFUSE" {
                    *classes.entry(s(&c, "class").to_string()).or_default() += 1;
                }
            }
            if d == "REPAIR" {
                rep += 1;
            }
            *col_any.entry(s(&c, "c").to_string()).or_default() |= acted_on;
        }
    }
    json!({"cells": n, "action": rate(act, n), "repairs": rate(rep, n), "episodes_with_wrong_repair": wrong_eps,
        "columns_acted_on_in_any_seed": rate(col_any.values().filter(|x| **x).count(), col_any.len()), "refusal_classes": classes,
        "acted_cells": acted, "acted_columns": col_any.iter().filter(|(_, v)| **v).map(|(k, _)| k.clone()).collect::<Vec<_>>()})
}

fn frontier_table(fr: &[&Value]) -> Value {
    let mut cells: BTreeMap<(u64, u64), BTreeMap<&str, (usize, usize, usize, usize)>> = BTreeMap::new();
    for r in fr {
        if b(r, "noop") {
            continue;
        }
        let (m, amp) = (r["frontier"]["m"].as_u64().unwrap_or(0), r["frontier"]["amp_pct"].as_u64().unwrap_or(0));
        let e = cells.entry((m, amp)).or_default();
        for name in ARMS {
            if let Some(a) = arm(r, name) {
                let x = e.entry(name).or_default();
                x.0 += 1;
                if b(a, "wrong") {
                    x.1 += 1;
                }
                if !a["repaired"].as_array().map(|y| y.is_empty()).unwrap_or(true) {
                    x.2 += 1;
                }
                if b(a, "covered") {
                    x.3 += 1;
                }
            }
        }
    }
    let rows: Vec<Value> = cells
        .iter()
        .map(|((m, amp), arms)| {
            json!({"m": m, "amp_pct": amp, "arms": arms.iter().map(|(k, (n, w, rp, cv))| (k.to_string(), json!({"episodes": n, "wrong": w, "repaired": rp, "covered": cv}))).collect::<serde_json::Map<_, _>>()})
        })
        .collect();
    json!(rows)
}

/// A5 (claim line): see PLAN_A section 4 and the prereg text
fn claim_a5(fr: &[&Value]) -> Value {
    let (mut n, mut guards_wrong, mut unsafe_n, mut unsafe_not_repaired, mut unsafe_dcert_wrong, mut safe_n, mut safe_refused) = (0, 0, 0, 0, 0, 0, 0);
    let (mut safe_guards_covered, mut safe_both_covered) = (0usize, 0usize);
    for r in fr {
        if b(r, "noop") || !b(r, "in_algebra") {
            continue;
        }
        let (Some(d), Some(g)) = (arm(r, "dcert_a"), arm(r, "naive_guards")) else { continue };
        n += 1;
        if b(g, "wrong") {
            guards_wrong += 1;
        }
        let some_wrong = ["naive", "naive_t01", "naive_guards"].iter().any(|x| arm(r, x).map(|a| b(a, "wrong")).unwrap_or(false));
        let refused = targets_any(d, "REFUSE");
        if some_wrong {
            unsafe_n += 1;
            if !targets_any(d, "REPAIR") {
                unsafe_not_repaired += 1;
            }
            if b(d, "wrong") {
                unsafe_dcert_wrong += 1;
            }
        } else {
            safe_n += 1;
            if refused {
                safe_refused += 1;
            }
            // review fix (question 3): the rule must also KEEP the exact repairs plain guards make where no baseline is wrong
            if b(g, "covered") {
                safe_guards_covered += 1;
                if b(d, "covered") {
                    safe_both_covered += 1;
                }
            }
        }
    }
    let coincide = if unsafe_n == 0 { f64::NAN } else { unsafe_not_repaired as f64 / unsafe_n as f64 };
    let retain = if safe_guards_covered == 0 { f64::NAN } else { safe_both_covered as f64 / safe_guards_covered as f64 };
    let fired = guards_wrong < A5_MIN_GUARDS_WRONG || !(coincide >= A5_COINCIDE_MIN) || unsafe_dcert_wrong > 0 || !(retain >= A5_RETAIN_MIN);
    json!({"fired": fired, "frontier_in_algebra_episodes": n, "naive_guards_wrong_repairs": guards_wrong, "cells_where_some_baseline_arm_is_wrong": unsafe_n,
        "of_which_dcert_a_did_not_repair": unsafe_not_repaired, "of_which_dcert_a_wrong": unsafe_dcert_wrong, "coincidence": if coincide.is_nan() { Value::Null } else { json!(coincide) },
        "descriptive_refusal_rate_on_cells_where_no_baseline_is_wrong": json!({"k": safe_refused, "n": safe_n}),
        "retained_coverage_where_no_baseline_is_wrong": json!({"k": safe_both_covered, "n": safe_guards_covered, "rate": if retain.is_nan() { Value::Null } else { json!(retain) }}),
        "rule": format!("fires if naive+guards has fewer than {A5_MIN_GUARDS_WRONG} wrong repairs on the in-algebra frontier, or dcert-A did not abstain in >= {A5_COINCIDE_MIN} of the cells where some baseline arm is wrong, or dcert-A is itself wrong in one of them, or dcert-A covers < {A5_RETAIN_MIN} of the cells that naive+guards repairs exactly and where no baseline arm is wrong")})
}

/// A6 (claim line, audit on the holdout pair). `adj`: {"labels": {"<sample id>": "<kind>"}}
fn claim_a6(audit: Option<&Value>, adj: Option<&Value>, key: Option<&Value>) -> Value {
    let Some(a) = audit else { return json!({"status": "INCOMPLETE", "why": "no audit record"}) };
    let cells = a["u1_cells"].as_u64().unwrap_or(0);
    let by_kind = a["by_kind"].as_object().cloned().unwrap_or_default();
    let named: u64 = by_kind.iter().filter(|(k, _)| k.as_str() != "other").map(|(_, v)| v.as_u64().unwrap_or(0)).sum();
    let coverage = if cells == 0 { f64::NAN } else { named as f64 / cells as f64 };
    let measure = json!({"u1_cells": cells, "u2_cells": a["u2_cells"], "u1_records": a["u1_records"], "unedited_records": a["unedited_records"], "by_kind": by_kind,
        "share_of_u1_records_with_last_updated_t_moved": if a["u1_records"].as_u64().unwrap_or(0) == 0 { Value::Null } else { json!(a["u1_records_updated_t_moved"].as_f64().unwrap_or(0.0) / a["u1_records"].as_f64().unwrap_or(1.0)) },
        "pattern_coverage": if coverage.is_nan() { Value::Null } else { json!(coverage) }});
    if cells < A6_MIN_CELLS {
        return json!({"status": "VOID", "why": format!("fewer than {A6_MIN_CELLS} changed cells on unedited records: VOID is not a pass"), "measure": measure});
    }
    let (Some(adj), Some(key)) = (adj, key) else { return json!({"status": "INCOMPLETE", "why": "awaiting adjudication_e2a.json", "measure": measure}) };
    let labels = adj["labels"].as_object().cloned().unwrap_or_default();
    let truth = key["kinds"].as_object().cloned().unwrap_or_default();
    let (mut agree, mut n) = (0usize, 0usize);
    for (id, k) in &truth {
        if let Some(l) = labels.get(id) {
            n += 1;
            if l.as_str() == k.as_str() {
                agree += 1;
            }
        }
    }
    let prec = if n == 0 { f64::NAN } else { agree as f64 / n as f64 };
    let met = coverage >= A6_PATTERN_COVERAGE && prec >= A6_PRECISION;
    json!({"status": if n < truth.len() { "INCOMPLETE" } else if met { "SUPPORTED" } else { "DROPPED" }, "pattern_coverage_met": coverage >= A6_PATTERN_COVERAGE, "adjudicated_precision": rate(agree, n), "measure": measure})
}

pub fn score(records: &[Value], adjudication: Option<&Value>, sample_key: Option<&Value>) -> Value {
    let by = |k: &str| records.iter().filter(|r| s(r, "kind") == k).collect::<Vec<_>>();
    let (inj, full, abl, fr, nulls, audit) = (by("inj"), by("inj_full"), by("inj_abl"), by("frontier"), by("null"), by("audit"));
    let per_seed = crate::e1::inject::specs_for_seed(1).len();
    let n_fr = FRONTIER_SEEDS as usize * FRONTIER_SPECS.len() * FRONTIER_M.len() * FRONTIER_AMP_PCT.len();
    let n_full = full_specs().len();
    let complete = nulls.len() == crate::e1::SEEDS as usize && inj.len() == per_seed * PRIMARY_SEEDS as usize && full.len() == n_full && abl.len() == n_full && fr.len() == n_fr && audit.len() == 1;
    let g = |v: &Value, path: &[&str]| -> f64 {
        let mut x = v;
        for p in path {
            x = &x[*p];
        }
        x.as_f64().unwrap_or(f64::NAN)
    };
    let mut stats = serde_json::Map::new();
    for name in ARMS {
        stats.insert(name.into(), json!({"primary": arm_stats(&inj, name), "full_width": arm_stats(&full, name), "frontier": arm_stats(&fr, name), "null": null_stats(&nulls, name)}));
    }
    let abl_stats = json!({"e1_dcert_on_abl_seed": arm_stats(&abl, "e1_dcert"), "dcert_a_same_records": arm_stats(&abl, "dcert_a"), "e1_dcert_null_seed1": null_stats(&nulls, "e1_dcert")});
    // ---- kill lines
    // abl records duplicate episodes of inj (same ids, other kind): count unique ids for A1 over inj/full/frontier/null only
    let a1_wrong: usize = [&inj, &full, &fr].iter().map(|v| arm_stats(v, "dcert_a")["wrong_repair"]["k"].as_u64().unwrap_or(0) as usize).sum::<usize>() + nulls.iter().filter(|r| arm(r, "dcert_a").map(|a| b(a, "wrong")).unwrap_or(false)).count();
    let a2 = &stats["dcert_a"]["null"];
    let a2_rate = g(a2, &["action", "rate"]);
    let (cov_d, cov_n) = (g(&stats["dcert_a"]["primary"], &["coverage", "rate"]), g(&stats["naive"]["primary"], &["coverage", "rate"]));
    let a3_gap = (cov_n - cov_d) * 100.0;
    let d9 = stats["dcert_a"]["primary"]["d9_targets_repaired"]["k"].as_u64().unwrap_or(0) + stats["dcert_a"]["full_width"]["d9_targets_repaired"]["k"].as_u64().unwrap_or(0);
    let mut o4_silent = 0usize;
    let mut o4_n = 0usize;
    for r in inj.iter().chain(full.iter()) {
        if b(r, "noop") || s(r, "family") != "O4_mixed_regime" || !b(r, "target_read") {
            continue;
        }
        o4_n += 1;
        if let Some(a) = arm(r, "dcert_a") {
            if targets_all(a, "PASS") && delivered_bad(r) {
                o4_silent += 1;
            }
        }
    }
    let kill = json!({
        "A1": {"triggered": a1_wrong > 0, "dcert_a_wrong_repairs_all_sets": a1_wrong, "note": "scorer v2; primary + full-width + frontier + null episodes"},
        "A2": {"triggered": a2_rate > A2_MAX_ACTION_SHARE, "action_share_strict_all_null_episodes": a2_rate, "detail": a2},
        "A3": {"triggered": a3_gap > A3_COVERAGE_GAP_POINTS, "coverage_dcert_a": cov_d, "coverage_naive_tau05": cov_n, "gap_points_naive_minus_dcert_a": a3_gap},
        "A4": {"triggered": d9 > 0 || o4_silent > 0, "d9_targets_repaired": d9, "o4_q_read_passed_silently": {"k": o4_silent, "n": o4_n}},
    });
    // instrument checks (review fix): a kill line that had nothing to test cannot contribute to a PASS
    let d9_n = stats["dcert_a"]["primary"]["d9_targets_repaired"]["n"].as_u64().unwrap_or(0) + stats["dcert_a"]["full_width"]["d9_targets_repaired"]["n"].as_u64().unwrap_or(0);
    let num = |v: &Value| v.as_f64().or_else(|| v.as_str().and_then(|x| x.parse::<f64>().ok())).unwrap_or(f64::NAN);
    let touched: Vec<f64> = nulls.iter().map(|r| num(&r["witnesses_touched"]) / num(&r["witnesses_joined"])).collect();
    let touched_ok = !touched.is_empty() && touched.iter().all(|x| *x >= crate::e1::MIN_TOUCHED_SHARE);
    let instrument_ok = d9_n > 0 && o4_n > 0 && touched_ok;
    let instrument = json!({"valid": instrument_ok, "d9_episodes": d9_n, "o4_q_read_episodes": o4_n, "null_touched_share_by_seed": touched.iter().map(|x| if x.is_finite() { json!(x) } else { Value::Null }).collect::<Vec<_>>(),
        "rule": format!("valid iff A4 has at least one non-no-op D9 and one non-no-op Q-read O4 episode and every null episode has >= {} of its witnesses with a moved last_modified_t (real revisions present; E1's MIN_TOUCHED_SHARE)", crate::e1::MIN_TOUCHED_SHARE)});
    let a5 = claim_a5(&fr);
    let a6 = claim_a6(audit.first().map(|r| &r["report"]), adjudication, sample_key);
    let any_kill = kill.as_object().unwrap().values().any(|v| v["triggered"] == true);
    // a fired kill line stands even when the instrument check fails; only a PASS needs a valid instrument
    let label = if !complete { "INCOMPLETE" } else if any_kill { "STOP-A" } else if !instrument_ok { "INSTRUMENT-INVALID" } else { "PASS-A" };
    json!({
        "label": label, "complete": complete, "instrument": instrument,
        "counts": {"inj": inj.len(), "full": full.len(), "abl": abl.len(), "frontier": fr.len(), "frontier_planned": n_fr, "null": nulls.len(), "audit": audit.len(),
            "noop_inj": inj.iter().filter(|r| b(r, "noop")).count()},
        "kill": kill, "claim": {"A5": a5, "A6": a6}, "arms": stats, "ablation": abl_stats, "frontier_table": frontier_table(&fr),
        "secs": ARMS.iter().chain(["e1_dcert"].iter()).map(|n| (n.to_string(), json!(records.iter().filter_map(|r| arm(r, n)).filter_map(|a| a["secs"].as_f64()).sum::<f64>()))).collect::<serde_json::Map<_, _>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rec(kind: &str, fam: &str, arms: Value) -> Value {
        json!({"kind": kind, "id": format!("{kind}|{fam}"), "family": fam, "in_algebra": fam.starts_with("D") && fam != "D9_gross_to_net" && fam != "D7_drop", "oa": false, "noop": false, "target_read": true, "arms": arms})
    }
    fn blk(targets: Value, wrong: bool, covered: bool, repaired: Vec<&str>) -> Value {
        json!({"targets": targets, "untouched_nonpass": [], "repaired": repaired, "wrong": wrong, "covered": covered})
    }
    #[test]
    fn a5_fires_when_guards_never_wrong() {
        let ok = blk(json!([{"c": "a", "d": "REPAIR"}]), false, true, vec!["a"]);
        let recs = vec![rec("frontier", "D2_scale", json!({"dcert_a": ok.clone(), "naive_guards": ok.clone(), "naive": ok.clone(), "naive_t01": ok})) ];
        let r: Vec<&Value> = recs.iter().collect();
        assert_eq!(claim_a5(&r)["fired"], json!(true));
    }
    #[test]
    fn a5_holds_when_guards_wrong_and_dcert_a_abstains() {
        let bad = blk(json!([{"c": "a", "d": "REPAIR"}]), true, false, vec!["a"]);
        let ok = blk(json!([{"c": "a", "d": "REPAIR"}]), false, true, vec!["a"]);
        let ab = blk(json!([{"c": "a", "d": "REFUSE", "class": "AMBIGUOUS_SCALE"}]), false, false, vec![]);
        let unsafe_cell = rec("frontier", "D2_scale", json!({"dcert_a": ab.clone(), "naive_guards": bad.clone(), "naive": bad.clone(), "naive_t01": bad.clone()}));
        let safe_kept = rec("frontier", "D2_scale", json!({"dcert_a": ok.clone(), "naive_guards": ok.clone(), "naive": ok.clone(), "naive_t01": ok.clone()}));
        let safe_lost = rec("frontier", "D2_scale", json!({"dcert_a": ab.clone(), "naive_guards": ok.clone(), "naive": ok.clone(), "naive_t01": ok.clone()}));
        // one unsafe cell only: too thin (review fix), fires
        let one = vec![unsafe_cell.clone(), safe_kept.clone()];
        assert_eq!(claim_a5(&one.iter().collect::<Vec<_>>())["fired"], json!(true));
        // 5 unsafe cells, all abstained; 5 safe cells, 4 kept (0.80): holds
        let mut recs: Vec<Value> = (0..5).map(|_| unsafe_cell.clone()).collect();
        recs.extend((0..4).map(|_| safe_kept.clone()));
        recs.push(safe_lost.clone());
        let a = claim_a5(&recs.iter().collect::<Vec<_>>());
        assert_eq!(a["fired"], json!(false), "{a}");
        assert_eq!(a["coincidence"], json!(1.0));
        assert_eq!(a["retained_coverage_where_no_baseline_is_wrong"]["rate"], json!(0.8));
        // a rule that refuses everything coincides perfectly but keeps nothing: fires (review fix, question 3)
        let mut all_refuse: Vec<Value> = (0..5).map(|_| unsafe_cell.clone()).collect();
        all_refuse.extend((0..5).map(|_| safe_lost.clone()));
        assert_eq!(claim_a5(&all_refuse.iter().collect::<Vec<_>>())["fired"], json!(true));
    }
    #[test]
    fn a6_void_below_200_cells() {
        let audit = json!({"u1_cells": 150, "u2_cells": 100, "by_kind": {"precision_change": 150}, "u1_records": 100, "unedited_records": 1000, "u1_records_updated_t_moved": 0});
        assert_eq!(claim_a6(Some(&audit), None, None)["status"], json!("VOID"));
    }
    #[test]
    fn a6_needs_adjudication_then_decides() {
        let audit = json!({"u1_cells": 400, "u2_cells": 300, "by_kind": {"precision_change": 300, "other": 100}, "u1_records": 300, "unedited_records": 5000, "u1_records_updated_t_moved": 10});
        assert_eq!(claim_a6(Some(&audit), None, None)["status"], json!("INCOMPLETE"));
        let key = json!({"kinds": {"s1": "precision_change", "s2": "precision_change", "s3": "other", "s4": "other", "s5": "recount"}});
        let good = json!({"labels": {"s1": "precision_change", "s2": "precision_change", "s3": "other", "s4": "other", "s5": "recount"}});
        assert_eq!(claim_a6(Some(&audit), Some(&good), Some(&key))["status"], json!("SUPPORTED"));
        let bad = json!({"labels": {"s1": "other", "s2": "other", "s3": "other", "s4": "other", "s5": "recount"}});
        assert_eq!(claim_a6(Some(&audit), Some(&bad), Some(&key))["status"], json!("DROPPED"));
    }
    /// a complete synthetic record set in which nothing is wrong (counts follow the frozen plan)
    fn full_set(touched: &str) -> Vec<Value> {
        let ok = blk(json!([{"c": "a", "d": "REPAIR"}]), false, true, vec!["a"]);
        let refuse = blk(json!([{"c": "a", "d": "REFUSE", "class": "NON_VOCABULARY_FIT"}]), false, false, vec![]);
        let arms = |x: &Value| json!({"dcert_a": x.clone(), "naive_guards": x.clone(), "naive": x.clone(), "naive_t01": x.clone()});
        let per_seed = crate::e1::inject::specs_for_seed(1).len();
        let mut v = vec![];
        for i in 0..per_seed * PRIMARY_SEEDS as usize {
            let (fam, a) = match i % 3 { 0 => ("D2_scale", &ok), 1 => ("D9_gross_to_net", &refuse), _ => ("O4_mixed_regime", &refuse) };
            let mut r = rec("inj", fam, arms(a));
            r["id"] = json!(format!("inj|{i}"));
            v.push(r);
        }
        for kind in ["inj_full", "inj_abl"] {
            for i in 0..full_specs().len() {
                let mut r = rec(kind, "D2_scale", arms(&ok));
                r["id"] = json!(format!("{kind}|{i}"));
                v.push(r);
            }
        }
        for i in 0..FRONTIER_SEEDS as usize * FRONTIER_SPECS.len() * FRONTIER_M.len() * FRONTIER_AMP_PCT.len() {
            let mut r = rec("frontier", "D2_scale", arms(&ok));
            r["id"] = json!(format!("frontier|{i}"));
            r["frontier"] = json!({"m": 100, "amp_pct": 0});
            v.push(r);
        }
        for seed in 1..=crate::e1::SEEDS {
            let cols: Vec<Value> = (0..33).map(|c| json!({"c": format!("c{c}"), "d": "PASS", "class": ""})).collect();
            let a = json!({"wrong": false, "cols": cols});
            v.push(json!({"kind": "null", "id": format!("null|s{seed}"), "seed": seed, "witnesses_joined": "100000", "witnesses_touched": touched, "arms": {"dcert_a": a.clone(), "naive": a.clone(), "naive_t01": a.clone(), "naive_guards": a}}));
        }
        v.push(json!({"kind": "audit", "id": "audit|H->h0", "report": {"u1_cells": 0, "u2_cells": 0, "by_kind": {}, "u1_records": 0, "unedited_records": 1000, "u1_records_updated_t_moved": 0}}));
        v
    }
    #[test]
    fn label_pass_stop_and_instrument_invalid() {
        let good = full_set("2000");
        let v = score(&good, None, None);
        assert_eq!(v["label"], json!("PASS-A"), "{}", v["kill"]);
        assert_eq!(v["instrument"]["valid"], json!(true));
        // a null pair without real revisions cannot support a PASS (A2 would be trivially clear)
        assert_eq!(score(&full_set("10"), None, None)["label"], json!("INSTRUMENT-INVALID"));
        // one wrong repair anywhere = STOP-A, also on the frontier, also when the instrument check fails
        for touched in ["2000", "10"] {
            let mut bad = full_set(touched);
            let i = bad.iter().position(|r| r["kind"] == "frontier").unwrap();
            bad[i]["arms"]["dcert_a"]["wrong"] = json!(true);
            let v = score(&bad, None, None);
            assert_eq!(v["label"], json!("STOP-A"));
            assert_eq!(v["kill"]["A1"]["triggered"], json!(true));
        }
        // a D9 target repaired by dcert-A = STOP-A (A4)
        let mut d9 = full_set("2000");
        let i = d9.iter().position(|r| r["family"] == "D9_gross_to_net").unwrap();
        d9[i]["arms"]["dcert_a"]["targets"] = json!([{"c": "a", "d": "REPAIR"}]);
        assert_eq!(score(&d9, None, None)["kill"]["A4"]["triggered"], json!(true));
        // HEAVY_REVISION refusals on untouched null columns count as action (A2): 4 of 33 columns in every seed = 12.1% > 10%
        let mut a2 = full_set("2000");
        for r in a2.iter_mut().filter(|r| r["kind"] == "null") {
            for c in 0..4 {
                r["arms"]["dcert_a"]["cols"][c] = json!({"c": format!("c{c}"), "d": "REFUSE", "class": "HEAVY_REVISION"});
            }
        }
        let v = score(&a2, None, None);
        assert_eq!(v["kill"]["A2"]["triggered"], json!(true), "{}", v["kill"]["A2"]);
        // 2 of 33 (the two scan counters) = 6.1%: not fired
        let mut a2b = full_set("2000");
        for r in a2b.iter_mut().filter(|r| r["kind"] == "null") {
            for c in 0..2 {
                r["arms"]["dcert_a"]["cols"][c] = json!({"c": format!("c{c}"), "d": "REFUSE", "class": "HEAVY_REVISION"});
            }
        }
        assert_eq!(score(&a2b, None, None)["kill"]["A2"]["triggered"], json!(false));
    }
    #[test]
    fn empty_records_are_incomplete() {
        assert_eq!(score(&[], None, None)["label"], json!("INCOMPLETE"));
    }
}
