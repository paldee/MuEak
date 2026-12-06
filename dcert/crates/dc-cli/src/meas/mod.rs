//! MEAS-A (claim (a), PLAN_A section 2): how much of the change between consecutive OpenFoodFacts revisions sits on records whose declared version
//! fields did not move (U1 / U2, by field and kind), with CIs, a blind adjudication sample for the kind detector, and the locked kill / narrowing lines.
//! The four pairs are fixed here; NO pair involves the E2-A holdout H (the runner never names H: tested). Constants are mirrored in prereg_meas_a.json.
use anyhow::{Context, Result};
use dc_engine::audit::{audit, blind_column_type, blind_instructions, cp_ci, AuditCfg, AuditReport, CellKind, TAXONOMY};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const KEY: &str = "code";
/// (id, old file, new file, old date, new date) -- files in data/a
pub const PAIRS: [(&str, &str, &str, &str, &str); 4] = [
    ("m2->m1", "off_1c2d438c.parquet", "off_eac88dec.parquet", "2026-06-25", "2026-07-26"),
    ("h0->a", "off_3dc10b54.parquet", "off_d8315cc6.parquet", "2026-09-23", "2026-10-21"),
    ("a->b", "off_d8315cc6.parquet", "off_09cc7403.parquet", "2026-10-21", "2026-11-17"),
    ("b->c", "off_09cc7403.parquet", "off_3f4070df.parquet", "2026-11-17", "2026-11-18"),
];
/// every data file the runner reads (hashed into the prereg); the holdout is not among them
pub const DATA_FILES: [(&str, &str); 6] = [("off_m2", "off_1c2d438c.parquet"), ("off_m1", "off_eac88dec.parquet"), ("off_h0", "off_3dc10b54.parquet"), ("off_a", "off_d8315cc6.parquet"), ("off_b", "off_09cc7403.parquet"), ("off_c", "off_3f4070df.parquet")];
/// a pair is POSITIVE when some field has a U1 share (changed cells on unedited records / unedited records) whose 95% CP lower bound is >= this (PLAN_A: 0.1% per column)
pub const POSITIVE_LOWER_BOUND: f64 = 0.001;
/// claim (a) "frequent" needs at least this many positive pairs of 4; at most 1 = anecdote (kill M1)
pub const FREQUENT_PAIRS: usize = 3;
pub const ANECDOTE_MAX_PAIRS: usize = 1;
/// strong form (truly silent): pooled over positive pairs, U2 cells >= this many AND U2 / U1 >= U2_MIN_RATIO (kill M2 otherwise)
pub const U2_MIN_CELLS: u64 = 200;
pub const U2_MIN_RATIO: f64 = 0.20;
/// review fix: a -> b is the discovery pair and cannot confirm itself; the strong form also needs U2_MIN_CELLS in at least one OTHER positive pair
pub const DISCOVERY_PAIR: &str = "a->b";
/// review fix (answer to question 1): a pair is VALID only with at least this many unedited joined records (a failed join or a tiny overlap must not
/// qualify by a small count; at this size the CP bound >= 0.001 already implies >= 120 U1 cells of the field) and with both further version fields present
pub const MIN_UNEDITED_RECORDS: u64 = 100_000;
pub const REQUIRED_CLOCKS: [&str; 2] = ["rev", "last_updated_t"];
/// narrowing N1: this share of U1 cells being NULL back-fill / NULL-out reduces the claim to "completeness fill"
pub const NULL_FILL_NARROW: f64 = 0.90;
/// detector adjudication (M3)
pub const SAMPLE_PER_KIND: usize = 50;
pub const ADJ_MIN_AGREEMENT: f64 = 0.80;
pub const ADJ_KIND_MIN_AGREEMENT: f64 = 0.70;
pub const ADJ_KIND_MIN_SHARE: f64 = 0.10;
pub const ADJ_KIND_MIN_SAMPLED: usize = 25;
pub const CAP_SECS: u64 = 3600;

pub fn params() -> Value {
    json!({
        "pairs": PAIRS.iter().map(|p| json!([p.0, p.1, p.2, p.3, p.4])).collect::<Vec<_>>(), "audit_cfg": AuditCfg::off(KEY),
        "positive_lower_bound": POSITIVE_LOWER_BOUND, "frequent_pairs": FREQUENT_PAIRS, "anecdote_max_pairs": ANECDOTE_MAX_PAIRS, "u2_min_cells": U2_MIN_CELLS, "u2_min_ratio": U2_MIN_RATIO,
        "discovery_pair": DISCOVERY_PAIR, "min_unedited_records": MIN_UNEDITED_RECORDS, "required_clocks": REQUIRED_CLOCKS,
        "null_fill_narrow": NULL_FILL_NARROW, "sample_per_kind": SAMPLE_PER_KIND, "adj_min_agreement": ADJ_MIN_AGREEMENT, "adj_kind_min_agreement": ADJ_KIND_MIN_AGREEMENT,
        "adj_kind_min_share": ADJ_KIND_MIN_SHARE, "adj_kind_min_sampled": ADJ_KIND_MIN_SAMPLED, "cap_secs": CAP_SECS, "ci": "Clopper-Pearson 95%, two-sided",
    })
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// one pair -> record (report without cells + the SAMPLE_PER_KIND smallest-hash cells of every kind: the pooled sample is the smallest-hash cells over all pairs)
pub fn run_pair(data: &Path, id: &str) -> Result<Value> {
    let p = PAIRS.iter().find(|p| p.0 == id).with_context(|| format!("unknown pair {id}"))?;
    let rep = audit(&data.join(p.1).display().to_string(), &data.join(p.2).display().to_string(), &AuditCfg::off(KEY))?;
    let mut by: BTreeMap<&str, Vec<(u64, &(String, String, CellKind, Option<String>, Option<String>))>> = BTreeMap::new();
    for c in &rep.cells {
        by.entry(c.2.name()).or_default().push((fnv(&format!("meas|{id}|{}|{}", c.0, c.1)), c));
    }
    let mut cand = vec![];
    for (_, mut v) in by {
        v.sort_by_key(|x| x.0);
        for (h, c) in v.into_iter().take(SAMPLE_PER_KIND) {
            cand.push(json!({"hash": h, "pair": id, "key": c.0, "column": c.1, "kind": c.2.name(), "old": c.3, "new": c.4}));
        }
    }
    let col_kind: BTreeMap<&str, &str> = rep.fields.iter().map(|f| (f.column.as_str(), f.kind.as_str())).collect();
    for c in cand.iter_mut() {
        let col = c["column"].as_str().unwrap_or("").to_string();
        c["column_type"] = json!(blind_column_type(&rep.cfg, &col, col_kind.get(col.as_str()).copied().unwrap_or("")));
    }
    let mut r = json!({"kind": "pair", "id": id, "old": p.1, "new": p.2, "old_date": p.3, "new_date": p.4, "report": serde_json::to_value(&rep)?, "candidates": cand});
    r["report"]["cells_omitted"] = json!(rep.cells.len());
    Ok(r)
}

/// pooled blind sample: (blind file, key file). Blind cells carry id, column, column_type, old, new ONLY.
pub fn make_sample(records: &[Value]) -> (Value, Value) {
    let mut by: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
    for r in records.iter().filter(|r| r["kind"] == "pair") {
        for c in r["candidates"].as_array().cloned().unwrap_or_default().iter().map(|c| Box::leak(Box::new(c.clone())) as &Value) {
            by.entry(c["kind"].as_str().unwrap_or("").to_string()).or_default().push(c);
        }
    }
    let mut chosen: Vec<&Value> = vec![];
    for (_, mut v) in by {
        v.sort_by_key(|c| c["hash"].as_u64().unwrap_or(0));
        chosen.extend(v.into_iter().take(SAMPLE_PER_KIND));
    }
    chosen.sort_by_key(|c| fnv(&format!("order|{}|{}|{}", c["pair"], c["key"], c["column"])));
    let (mut blind, mut key) = (vec![], serde_json::Map::new());
    for (i, c) in chosen.iter().enumerate() {
        let id = format!("c{:04}", i + 1);
        blind.push(json!({"id": id, "column": c["column"], "column_type": c["column_type"], "old": c["old"], "new": c["new"]}));
        key.insert(id, json!({"kind": c["kind"], "pair": c["pair"]}));
    }
    (
        json!({"instructions": blind_instructions("adjudication_meas_a.json"),
            "taxonomy": TAXONOMY.iter().map(|(k, d)| json!({"kind": k, "definition": d})).collect::<Vec<_>>(), "cells": blind}),
        json!({"kinds": key}),
    )
}

fn pair_summary(r: &Value) -> Value {
    let rep: AuditReport = {
        let mut v = r["report"].clone();
        v.as_object_mut().map(|o| o.remove("cells_omitted"));
        serde_json::from_value(v).expect("audit report")
    };
    let (k, n, share, ci) = rep.u1_record_share();
    let mut fields = vec![];
    let mut positive = false;
    let valid = rep.unedited_records >= MIN_UNEDITED_RECORDS && REQUIRED_CLOCKS.iter().all(|c| rep.other_clocks_present.iter().any(|p| p == c));
    for f in &rep.fields {
        let (sh, ci) = rep.field_share(f);
        // usage-statistics fields (scan counters) are reported but can never make a pair positive
        let pos = valid && !f.stat && ci.0 >= POSITIVE_LOWER_BOUND;
        positive |= pos;
        if f.u1 > 0 || f.changed > 0 {
            fields.push(json!({"column": f.column, "type": f.kind, "usage_statistic_excluded_from_all_lines": f.stat, "changed": f.changed, "on_edited": f.changed_on_edited, "u1": f.u1, "u1r": f.u1r, "u2": f.u2, "u1_share_of_unedited_records": sh, "ci95": [ci.0, ci.1], "positive": pos, "by_kind": f.by_kind}));
        }
    }
    let (ku2, ci2) = (rep.u2_records, cp_ci(rep.u2_records, rep.unedited_records));
    json!({"id": r["id"], "old_date": r["old_date"], "new_date": r["new_date"], "joined": rep.joined, "edited_records": rep.edited_records, "unedited_records": rep.unedited_records,
        "u1_records": {"k": k, "n": n, "share": share, "ci95": [ci.0, ci.1]}, "u2_records": {"k": ku2, "n": rep.unedited_records, "ci95": [ci2.0, ci2.1]}, "u1_records_updated_t_moved": rep.u1_records_updated_t_moved,
        "valid": valid, "other_clocks_present": rep.other_clocks_present,
        "base_rate_unedited_records": {"last_updated_t_moved": rep.unedited_updated_t_moved, "rev_moved": rep.unedited_rev_moved, "n": rep.unedited_records},
        "u1_cells": rep.u1_cells, "u2_cells": rep.u2_cells, "by_kind": rep.by_kind, "positive": positive, "fields": fields})
}

/// verdict: pure function of the pair records and the (optional) adjudication
pub fn score(records: &[Value], adjudication: Option<&Value>, sample_key: Option<&Value>) -> Value {
    let pairs: Vec<&Value> = PAIRS.iter().filter_map(|p| records.iter().find(|r| r["kind"] == "pair" && r["id"] == p.0)).collect();
    let complete = pairs.len() == PAIRS.len();
    let sums: Vec<Value> = pairs.iter().map(|r| pair_summary(r)).collect();
    let positive: Vec<&Value> = sums.iter().filter(|s| s["positive"] == true).collect();
    let all_valid = sums.iter().all(|s| s["valid"] == true);
    let u2_outside_discovery = positive.iter().any(|s| s["id"] != DISCOVERY_PAIR && s["u2_cells"].as_u64().unwrap_or(0) >= U2_MIN_CELLS);
    let (u1_pos, u2_pos): (u64, u64) = positive.iter().fold((0, 0), |a, s| (a.0 + s["u1_cells"].as_u64().unwrap_or(0), a.1 + s["u2_cells"].as_u64().unwrap_or(0)));
    let mut kinds: BTreeMap<String, u64> = BTreeMap::new();
    for s in &sums {
        for (k, v) in s["by_kind"].as_object().cloned().unwrap_or_default() {
            *kinds.entry(k).or_default() += v.as_u64().unwrap_or(0);
        }
    }
    let u1_all: u64 = kinds.values().sum();
    let nullfill = (kinds.get("null_backfill").copied().unwrap_or(0) + kinds.get("null_out").copied().unwrap_or(0)) as f64 / u1_all.max(1) as f64;
    let m1 = positive.len() <= ANECDOTE_MAX_PAIRS;
    let ratio = if u1_pos == 0 { f64::NAN } else { u2_pos as f64 / u1_pos as f64 };
    let m2 = !(u2_pos >= U2_MIN_CELLS && ratio >= U2_MIN_RATIO && u2_outside_discovery);
    // M3 detector adjudication
    let m3 = match (adjudication, sample_key) {
        (Some(a), Some(k)) => {
            let labels = a["labels"].as_object().cloned().unwrap_or_default();
            let truth = k["kinds"].as_object().cloned().unwrap_or_default();
            let (mut agree, mut n) = (0usize, 0usize);
            let mut per: BTreeMap<String, (usize, usize)> = BTreeMap::new();
            for (id, t) in &truth {
                if let Some(l) = labels.get(id) {
                    let kind = t["kind"].as_str().unwrap_or("").to_string();
                    n += 1;
                    let e = per.entry(kind.clone()).or_default();
                    e.1 += 1;
                    if l.as_str() == Some(kind.as_str()) {
                        agree += 1;
                        e.0 += 1;
                    }
                }
            }
            let overall = if n == 0 { f64::NAN } else { agree as f64 / n as f64 };
            let mut failing = vec![];
            for (k, (ag, nn)) in &per {
                let share = kinds.get(k).copied().unwrap_or(0) as f64 / u1_all.max(1) as f64;
                if share >= ADJ_KIND_MIN_SHARE && *nn >= ADJ_KIND_MIN_SAMPLED && (*ag as f64 / *nn as f64) < ADJ_KIND_MIN_AGREEMENT {
                    failing.push(k.clone());
                }
            }
            let ci = cp_ci(agree as u64, n as u64);
            json!({"status": if n < truth.len() { "INCOMPLETE" } else if overall >= ADJ_MIN_AGREEMENT && failing.is_empty() { "SUPPORTED" } else { "KILLED" }, "agreement": overall, "k": agree, "n": n, "ci95": [ci.0, ci.1],
                "per_kind": per.iter().map(|(k, (a, n))| (k.clone(), json!({"agree": a, "n": n}))).collect::<serde_json::Map<_, _>>(), "kinds_below_per_kind_threshold": failing})
        }
        _ => json!({"status": "INCOMPLETE", "why": "awaiting adjudication_meas_a.json"}),
    };
    let claim = if !complete {
        "INCOMPLETE"
    } else if !all_valid {
        "INVALID-PAIR"
    } else if m1 {
        "KILLED-M1-anecdote"
    } else if m2 {
        "WEAK-FORM-ONLY-M2"
    } else if m3["status"] == "KILLED" {
        "KILLED-M3-detector"
    } else if m3["status"] == "INCOMPLETE" {
        "INCOMPLETE-ADJUDICATION"
    } else if positive.len() >= FREQUENT_PAIRS {
        // review fix: two positive pairs are "sporadic" and must not carry the same label as three or four
        "SUPPORTED-RECURRENT"
    } else {
        "SUPPORTED-SPORADIC"
    };
    let frequency = if positive.len() >= FREQUENT_PAIRS { "recurrent (>= 3 of 4 pairs)" } else if positive.len() > ANECDOTE_MAX_PAIRS { "sporadic (2 of 4 pairs)" } else { "anecdote (<= 1 of 4 pairs)" };
    json!({
        "claim_a": claim, "frequency": frequency, "complete": complete, "all_pairs_valid": all_valid, "pairs": sums,
        "pooled": {"positive_pairs": positive.len(), "u1_cells_all_pairs": u1_all, "u1_cells_positive_pairs": u1_pos, "u2_cells_positive_pairs": u2_pos, "u2_over_u1": if ratio.is_nan() { Value::Null } else { json!(ratio) }, "by_kind": kinds, "null_fill_share": nullfill},
        "lines": {
            "M1_anecdote": {"fired": m1, "rule": format!("<= {ANECDOTE_MAX_PAIRS} of 4 pairs positive (a pair is positive if some field has a U1 share with CP lower bound >= {POSITIVE_LOWER_BOUND})"), "positive_pairs": positive.len(), "frequent_needs": FREQUENT_PAIRS},
            "M2_declared_by_other_version_fields": {"fired": m2, "rule": format!("pooled over positive pairs U2 cells >= {U2_MIN_CELLS} and U2/U1 >= {U2_MIN_RATIO} and >= {U2_MIN_CELLS} U2 cells in a positive pair other than {DISCOVERY_PAIR}, else the strong (truly silent) form is dropped"), "u2": u2_pos, "u1": u1_pos, "u2_outside_discovery_pair": u2_outside_discovery},
            "M3_detector": m3,
            "N1_null_fill_only": {"fired": nullfill >= NULL_FILL_NARROW, "share": nullfill, "rule": format!("NULL back-fill / NULL-out >= {NULL_FILL_NARROW} of U1 cells: the claim narrows to completeness fill, not value reprocessing")},
        },
    })
}

pub struct RunCfg {
    pub jsonl: PathBuf,
    pub cap_secs: u64,
    pub max_jobs: Option<usize>,
}
pub const EXIT_DONE: i32 = 0;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_PARTIAL: i32 = 3;
pub const EXIT_NO_APPROVAL: i32 = 4;
pub const EXIT_NOT_FROZEN: i32 = 5;
pub const EXIT_OVER_BUDGET: i32 = 6;
pub const EXIT_STOP: i32 = 42;

pub fn read_records(path: &Path) -> Result<Vec<Value>> {
    if !path.exists() {
        return Ok(vec![]);
    }
    crate::e1::score::read_jsonl(path)
}
/// resumable: finished pairs are skipped. Budget: after the first pair the projection (4 x its seconds) must fit the cap, else exit 6.
pub fn run_chain(data: &Path, cfg: &RunCfg) -> Result<i32> {
    use std::io::Write;
    let prior = read_records(&cfg.jsonl)?;
    let done: Vec<String> = prior.iter().filter_map(|r| r["id"].as_str().map(String::from)).collect();
    let prior_secs: f64 = prior.iter().filter_map(|r| r["job_secs"].as_f64()).sum();
    let t0 = Instant::now();
    let mut ran = 0usize;
    for p in PAIRS.iter().filter(|p| !done.iter().any(|d| d == p.0)) {
        if prior_secs + t0.elapsed().as_secs_f64() >= cfg.cap_secs as f64 {
            return Ok(EXIT_STOP);
        }
        if cfg.max_jobs.map(|m| ran >= m).unwrap_or(false) {
            return Ok(EXIT_PARTIAL);
        }
        let tj = Instant::now();
        let mut r = run_pair(data, p.0)?;
        r["job_secs"] = json!(tj.elapsed().as_secs_f64());
        if let Some(d) = cfg.jsonl.parent() {
            std::fs::create_dir_all(d)?;
        }
        writeln!(std::fs::OpenOptions::new().create(true).append(true).open(&cfg.jsonl)?, "{}", serde_json::to_string(&r)?)?;
        ran += 1;
        let remaining = PAIRS.len() - done.len() - ran;
        if ran == 1 && prior_secs + tj.elapsed().as_secs_f64() * (1.0 + remaining as f64) > cfg.cap_secs as f64 {
            eprintln!("OVER BUDGET: projected over the cap after the first pair");
            return Ok(EXIT_OVER_BUDGET);
        }
    }
    Ok(EXIT_DONE)
}

pub struct Gate<'a> {
    pub root: &'a Path,
    pub prereg: &'a Path,
    pub approval: &'a Path,
    pub data: &'a Path,
}
pub fn gates(g: &Gate) -> (i32, String) {
    use crate::e1::sha256::sha256_file;
    if !g.approval.exists() {
        return (EXIT_NO_APPROVAL, format!("refused: no approval file {}", g.approval.display()));
    }
    let p: Value = match std::fs::read_to_string(g.prereg).ok().and_then(|t| serde_json::from_str(&t).ok()) {
        Some(v) => v,
        None => return (EXIT_NOT_FROZEN, format!("refused: cannot read prereg {}", g.prereg.display())),
    };
    if !p["status"].as_str().unwrap_or("").starts_with("FROZEN") {
        return (EXIT_NOT_FROZEN, "refused: prereg_meas_a.json status is not FROZEN".into());
    }
    if p["params"] != params() {
        return (EXIT_NOT_FROZEN, "refused: prereg params differ from the compiled constants".into());
    }
    let code = p["code_sha256"].as_object().cloned().unwrap_or_default();
    if code.is_empty() {
        return (EXIT_NOT_FROZEN, "refused: prereg lists no code_sha256".into());
    }
    for (rel, h) in code {
        match sha256_file(&g.root.join(&rel)) {
            Ok(x) if Some(x.as_str()) == h.as_str() => {}
            Ok(x) => return (EXIT_NOT_FROZEN, format!("refused: code sha256 mismatch for {rel}: {x}")),
            Err(e) => return (EXIT_NOT_FROZEN, format!("refused: cannot hash {rel}: {e}")),
        }
    }
    for (name, file) in DATA_FILES {
        let want = p["data_sha256"][name].as_str().unwrap_or("");
        if want.is_empty() || want.starts_with("PLACEHOLDER") {
            return (EXIT_NOT_FROZEN, format!("refused: data sha256 for {name} is a placeholder"));
        }
        match sha256_file(&g.data.join(file)) {
            Ok(x) if x == want => {}
            Ok(x) => return (EXIT_NOT_FROZEN, format!("refused: data hash mismatch for {file}: {x}")),
            Err(e) => return (EXIT_NOT_FROZEN, format!("refused: cannot hash {file}: {e}")),
        }
    }
    (0, String::new())
}

pub fn write_outputs(results: &Path) -> Result<i32> {
    let recs = read_records(&results.join("pairs.jsonl"))?;
    let (blind, key) = make_sample(&recs);
    // the blind sample is written ONCE, when the last pair is done and before any adjudication can exist; it is never overwritten afterwards
    if recs.len() == PAIRS.len() && !results.join("blind_sample_meas_a.json").exists() {
        if results.join("adjudication_meas_a.json").exists() {
            anyhow::bail!("adjudication_meas_a.json exists before the blind sample was written: refusing (the sample must precede any adjudication)");
        }
        std::fs::write(results.join("sample_key_meas_a.json"), serde_json::to_string_pretty(&key)?)?;
        std::fs::write(results.join("blind_sample_meas_a.json"), serde_json::to_string_pretty(&blind)?)?;
    }
    let rd = |n: &str| -> Option<Value> { std::fs::read_to_string(results.join(n)).ok().and_then(|t| serde_json::from_str(&t).ok()) };
    let v = score(&recs, rd("adjudication_meas_a.json").as_ref(), rd("sample_key_meas_a.json").as_ref());
    std::fs::write(results.join("verdict_meas_a.json"), serde_json::to_string_pretty(&v)?)?;
    Ok(if v["complete"] == true { EXIT_DONE } else { EXIT_PARTIAL })
}
