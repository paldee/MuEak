//! E2-A runner: approval + freeze gates, resumable sharded job chain, budget guard, scoring hand-off.
//! Exit codes (as E1): 0 done, 2 usage / tests, 3 partial (rerun resumes), 4 no approval file, 5 not frozen / hash or params mismatch,
//! 6 projected over the CPU budget (nothing more started), 42 STOP (hard cap reached, or a KILL line fired in `score`).
use super::arms::*;
use super::episode::{build_episode_ex, Frontier};
use super::*;
use crate::e1::eval::{compute_truth, ensure_history, write_q, Ctx};
use crate::e1::inject::{panel_columns, specs_for_seed};
use crate::e1::sha256::sha256_file;
use crate::e1::{all_scored, KEY, Q_READ};
use anyhow::{Context, Result};
use dc_engine::audit::{audit, AuditCfg, CellKind};
use dc_engine::dcert_a::Mode;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const EXIT_DONE: i32 = 0;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_PARTIAL: i32 = 3;
pub const EXIT_NO_APPROVAL: i32 = 4;
pub const EXIT_NOT_FROZEN: i32 = 5;
pub const EXIT_OVER_BUDGET: i32 = 6;
pub const EXIT_INSTRUMENT: i32 = 7;
pub const EXIT_STOP: i32 = 42;

/// Prepared inputs. `old` -> `new` is the test pair (H -> h0); `calib_old` -> `calib_new` the calibration pair (m2 -> m1): neither involves the other
/// pair's files. `results` receives the blind audit sample.
#[derive(Clone, Debug)]
pub struct Ctx2 {
    pub work: PathBuf,
    pub results: PathBuf,
    pub old: PathBuf,
    pub new: PathBuf,
    pub calib_old: PathBuf,
    pub calib_new: PathBuf,
}
impl Ctx2 {
    fn e1(&self) -> Ctx {
        // e1 helpers only use `work` (build) and h0 -> a (history): h0 := calib_old, a := calib_new
        Ctx { work: self.work.clone(), a: self.calib_new.clone(), b: self.new.clone(), h0: self.calib_old.clone() }
    }
}

#[derive(Clone, Debug)]
pub enum Job {
    Null(u64),
    Inj(Spec),
    Full(Spec),
    Abl(Spec),
    Frontier(Spec, usize, u32),
    Audit,
}
use crate::e1::inject::Spec;
impl Job {
    pub fn id(&self) -> String {
        match self {
            Job::Null(s) => format!("null|s{s}"),
            Job::Inj(sp) => sp.id(),
            Job::Abl(sp) => format!("abl|{}", sp.id()),
            Job::Full(sp) => format!("full|{}", sp.id()),
            Job::Frontier(sp, m, a) => format!("frontier|{}|m{m}|a{a}", sp.id()),
            Job::Audit => "audit|H->h0".into(),
        }
    }
}
pub fn plan(phases: &[&str]) -> Vec<(String, Job)> {
    let mut v = vec![];
    for ph in phases {
        match *ph {
            "audit" => v.push(("audit".to_string(), Job::Audit)),
            "null" => {
                for seed in 1..=crate::e1::SEEDS {
                    v.push(("null".to_string(), Job::Null(seed)));
                }
            }
            "inj" => {
                for seed in 1..=PRIMARY_SEEDS {
                    for sp in specs_for_seed(seed) {
                        v.push(("inj".to_string(), Job::Inj(sp)));
                    }
                }
            }
            "full" => {
                for sp in full_specs() {
                    v.push(("full".to_string(), Job::Full(sp)));
                }
            }
            "abl" => {
                // ABLATION_SEEDS = 1: the same seed-1 list as the full-width set
                for sp in full_specs() {
                    v.push(("abl".to_string(), Job::Abl(sp)));
                }
            }
            "frontier" => {
                for seed in 1..=FRONTIER_SEEDS {
                    for sp in frontier_specs(seed) {
                        for m in FRONTIER_M {
                            for a in FRONTIER_AMP_PCT {
                                v.push(("frontier".to_string(), Job::Frontier(sp.clone(), m, a)));
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    v
}

fn target_read(spec: &Spec) -> bool {
    spec.cols.iter().any(|c| Q_READ.contains(&c.as_str()))
}

/// one injection-type episode (primary / full-width / ablation / frontier)
fn run_inj(ctx: &Ctx2, spec: &Spec, kind: &str, fr: &Frontier, id: String) -> Result<Value> {
    let cols = if kind == "inj_full" { all_scored() } else { panel_columns(spec) };
    let tag = format!("{kind}_{id}");
    let ep = build_episode_ex(&ctx.work, &tag, &ctx.old, &ctx.new, &crate::e1::eval::inj_buckets(spec.seed), &cols, Some(spec), fr)?;
    let mut rec = json!({
        "kind": kind, "id": id, "family": spec.family.name(), "cols": spec.cols, "seed": spec.seed, "in_algebra": spec.family.in_algebra(), "refusal": spec.family.refusal(), "oa": spec.family.out_of_algebra(),
        "noop": ep.noop, "rows_ref": ep.rows_ref, "rows_new": ep.rows_new, "fresh_rows": ep.fresh_rows, "panel_cols": ep.cols.iter().map(|c| c.0.clone()).collect::<Vec<_>>(), "target_read": target_read(spec),
    });
    if kind == "frontier" {
        rec["frontier"] = json!({"m": fr.m, "amp_pct": fr.amp_pct});
    }
    if ep.noop {
        let _ = std::fs::remove_dir_all(ep.ref_p.parent().unwrap());
        return Ok(rec);
    }
    let truth = compute_truth(&ep)?;
    rec["delivered_err"] = json!(truth.delivered_err);
    rec["delivered_rel"] = if truth.delivered_rel.is_finite() { json!(truth.delivered_rel) } else { json!(null) };
    rec["delivered_rel_inf"] = json!(!truth.delivered_rel.is_finite());
    let mut arms = serde_json::Map::new();
    let da = run_dcert_a(&ep, Mode::Full)?;
    arms.insert("dcert_a".into(), judge_arm(&ep, &truth, &spec.cols, &da)?);
    if kind != "inj_abl" {
        for (name, out) in run_naive(&ep)? {
            arms.insert(name.into(), judge_arm(&ep, &truth, &spec.cols, &out)?);
        }
        let g = run_dcert_a(&ep, Mode::NaiveGuards)?;
        arms.insert("naive_guards".into(), judge_arm(&ep, &truth, &spec.cols, &g)?);
    }
    if kind == "inj_abl" {
        let qf = write_q(&ctx.work)?;
        let hist = ensure_history(&ctx.e1(), spec.seed)?;
        let e1 = run_e1_dcert(&ep, &qf, &hist)?;
        arms.insert("e1_dcert".into(), judge_arm(&ep, &truth, &spec.cols, &e1)?);
    }
    rec["arms"] = Value::Object(arms);
    let _ = std::fs::remove_dir_all(ep.ref_p.parent().unwrap());
    Ok(rec)
}

fn run_null(ctx: &Ctx2, seed: u64) -> Result<Value> {
    let cols = all_scored();
    let fr = Frontier::default();
    let ep = build_episode_ex(&ctx.work, &format!("null_s{seed}"), &ctx.old, &ctx.new, &crate::e1::eval::null_buckets(seed), &cols, None, &fr)?;
    let truth = compute_truth(&ep)?;
    let mut rec = json!({"kind": "null", "id": format!("null|s{seed}"), "seed": seed, "rows_ref": ep.rows_ref, "rows_new": ep.rows_new, "fresh_rows": ep.fresh_rows});
    // natural revision descriptives (never outcomes): share of witnesses whose last_modified_t differs
    let db = dc_io::Db::open_mem()?;
    let bl = crate::e1::eval::null_buckets(seed).iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
    let q = |p: &Path| p.display().to_string().replace('\'', "''");
    let t = db.rows_str(
        &format!("SELECT CAST(count(*) AS VARCHAR), CAST(sum(CASE WHEN a.last_modified_t IS DISTINCT FROM b.last_modified_t THEN 1 ELSE 0 END) AS VARCHAR) FROM read_parquet('{}') a JOIN read_parquet('{}') b USING (code) WHERE a._bucket IN ({bl})", q(&ctx.old), q(&ctx.new)),
        2,
    )?;
    rec["witnesses_joined"] = json!(t[0][0]);
    rec["witnesses_touched"] = json!(t[0][1]);
    let mut arms = serde_json::Map::new();
    let mut outs: Vec<(&str, ArmOut)> = vec![("dcert_a", run_dcert_a(&ep, Mode::Full)?), ("naive_guards", run_dcert_a(&ep, Mode::NaiveGuards)?)];
    outs.extend(run_naive(&ep)?);
    if seed <= ABLATION_SEEDS {
        let qf = write_q(&ctx.work)?;
        let hist = ensure_history(&ctx.e1(), seed)?;
        outs.push(("e1_dcert", run_e1_dcert(&ep, &qf, &hist)?));
    }
    for (name, out) in outs {
        let mut j = judge_arm(&ep, &truth, &[], &out)?;
        j["cols"] = json!(col_rows(&out));
        arms.insert(name.into(), j);
    }
    rec["arms"] = Value::Object(arms);
    let _ = std::fs::remove_dir_all(ep.ref_p.parent().unwrap());
    Ok(rec)
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
use dc_engine::audit::{blind_column_type, blind_instructions, TAXONOMY};

fn run_audit(ctx: &Ctx2) -> Result<Value> {
    let rep = audit(&ctx.old.display().to_string(), &ctx.new.display().to_string(), &AuditCfg::off(KEY))?;
    // blind sample: up to A6_SAMPLE_PER_KIND cells per detector kind, ordered by a seeded hash of (key, column); the adjudicator sees column, value type, old, new, NOT the label
    let mut by: std::collections::BTreeMap<&'static str, Vec<&(String, String, CellKind, Option<String>, Option<String>)>> = Default::default();
    for c in &rep.cells {
        by.entry(c.2.name()).or_default().push(c);
    }
    let (mut blind, mut key) = (vec![], serde_json::Map::new());
    let mut all: Vec<(u64, &(String, String, CellKind, Option<String>, Option<String>))> = vec![];
    for (_, mut v) in by {
        v.sort_by_key(|c| fnv(&format!("e2a|{}|{}", c.0, c.1)));
        all.extend(v.into_iter().take(A6_SAMPLE_PER_KIND).map(|c| (fnv(&format!("order|{}|{}", c.0, c.1)), c)));
    }
    all.sort_by_key(|x| x.0);
    let kinds_of_col: std::collections::HashMap<&str, &str> = rep.fields.iter().map(|f| (f.column.as_str(), f.kind.as_str())).collect();
    for (i, (_, c)) in all.iter().enumerate() {
        let id = format!("c{:04}", i + 1);
        blind.push(json!({"id": id, "column": c.1, "column_type": blind_column_type(&rep.cfg, &c.1, kinds_of_col.get(c.1.as_str()).copied().unwrap_or("")), "old": c.3, "new": c.4}));
        key.insert(id, json!(c.2.name()));
    }
    std::fs::create_dir_all(&ctx.results)?;
    std::fs::write(
        ctx.results.join("blind_audit_sample.json"),
        serde_json::to_string_pretty(&json!({"instructions": blind_instructions("adjudication_e2a.json"),
            "taxonomy": TAXONOMY.iter().map(|(k, d)| json!({"kind": k, "definition": d})).collect::<Vec<_>>(), "cells": blind}))?,
    )?;
    std::fs::write(ctx.results.join("audit_sample_key.json"), serde_json::to_string_pretty(&json!({"kinds": key}))?)?;
    let mut r = json!({"kind": "audit", "id": "audit|H->h0", "report": serde_json::to_value(&rep)?, "sample_cells": blind.len()});
    r["report"]["cells_omitted"] = json!(rep.cells.len());
    Ok(r)
}

pub fn execute(ctx: &Ctx2, job: &Job) -> Result<Value> {
    let none = Frontier::default();
    match job {
        Job::Null(seed) => run_null(ctx, *seed),
        Job::Inj(sp) => run_inj(ctx, sp, "inj", &none, sp.id()),
        Job::Full(sp) => run_inj(ctx, sp, "inj_full", &none, sp.id()),
        Job::Abl(sp) => run_inj(ctx, sp, "inj_abl", &none, sp.id()),
        Job::Frontier(sp, m, a) => {
            let fr = Frontier { m: Some(*m), amp_pct: *a, pool: Some((ctx.calib_old.clone(), ctx.calib_new.clone())), seed: sp.seed };
            run_inj(ctx, sp, "frontier", &fr, format!("{}|m{m}|a{a}", sp.id()))
        }
        Job::Audit => run_audit(ctx),
    }
}

fn peak_rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:")).and_then(|l| l.split_whitespace().nth(1)?.parse().ok())).unwrap_or(0)
}

pub struct RunCfg {
    pub jsonl: PathBuf,
    pub cap_secs: u64,
    pub max_jobs: Option<usize>,
    pub phases: Vec<String>,
    pub shard: Option<(usize, usize)>,
}
pub fn read_all(dir: &Path) -> Result<Vec<Value>> {
    let mut files: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with("episodes") && n.ends_with(".jsonl")).unwrap_or(false)).collect(),
        Err(_) => vec![],
    };
    files.sort();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut out = vec![];
    for f in files {
        for r in crate::e1::score::read_jsonl(&f)? {
            if seen.insert((r["kind"].as_str().unwrap_or("").to_string(), r["id"].as_str().unwrap_or("").to_string())) {
                out.push(r);
            }
        }
    }
    Ok(out)
}
fn done_key(r: &Value) -> String {
    let id = r["id"].as_str().unwrap_or("").to_string();
    match r["kind"].as_str().unwrap_or("") {
        "inj_abl" => format!("abl|{id}"),
        "inj_full" => format!("full|{id}"),
        "frontier" => format!("frontier|{id}"),
        _ => id,
    }
}
pub fn run_chain(ctx: &Ctx2, cfg: &RunCfg) -> Result<i32> {
    let phases: Vec<&str> = cfg.phases.iter().map(|s| s.as_str()).collect();
    let jobs: Vec<(String, Job)> = plan(&phases).into_iter().enumerate().filter(|(i, _)| cfg.shard.map(|(k, n)| i % n == k).unwrap_or(true)).map(|(_, j)| j).collect();
    let prior = if cfg.jsonl.exists() { crate::e1::score::read_jsonl(&cfg.jsonl)? } else { vec![] };
    let everything = match cfg.jsonl.parent() { Some(d) => read_all(d)?, None => prior.clone() };
    let done: HashSet<String> = everything.iter().map(done_key).collect();
    let prior_secs: f64 = prior.iter().filter_map(|r| r["job_secs"].as_f64()).sum();
    let todo: Vec<&(String, Job)> = jobs.iter().filter(|(_, j)| !done.contains(&j.id())).collect();
    eprintln!("e2a: {} planned, {} done, {} to run", jobs.len(), jobs.len() - todo.len(), todo.len());
    if let Some(p) = cfg.jsonl.parent() {
        std::fs::create_dir_all(p)?;
    }
    let t0 = Instant::now();
    let (mut ran, mut inj_secs, mut inj_n) = (0usize, 0.0f64, 0usize);
    let cnt = |ph: &str| todo.iter().filter(|(p, _)| p == ph).count() as f64;
    let (n_full, n_abl, n_fr, n_null) = (cnt("full"), cnt("abl"), cnt("frontier"), cnt("null"));
    let spent = |t0: &Instant| prior_secs + t0.elapsed().as_secs_f64();
    for (idx, (phase, job)) in todo.iter().enumerate() {
        if spent(&t0) >= cfg.cap_secs as f64 {
            eprintln!("STOP: cumulative CPU cap {} s reached ({:.0} s in earlier invocations, {} jobs now); raising the cap is an owner decision", cfg.cap_secs, prior_secs, ran);
            return Ok(EXIT_STOP);
        }
        if let Some(m) = cfg.max_jobs {
            if ran >= m {
                return Ok(EXIT_PARTIAL);
            }
        }
        let tj = Instant::now();
        let mut rec = execute(ctx, job).with_context(|| format!("job {}", job.id()))?;
        rec["job_secs"] = json!(tj.elapsed().as_secs_f64());
        rec["peak_rss_kb"] = json!(peak_rss_kb());
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&cfg.jsonl)?;
        writeln!(f, "{}", serde_json::to_string(&rec)?)?;
        f.flush()?;
        ran += 1;
        if phase == "inj" {
            inj_secs += tj.elapsed().as_secs_f64();
            inj_n += 1;
            if inj_n == PROJECT_AFTER_JOBS {
                let remaining_inj = todo.iter().skip(idx + 1).filter(|(p, _)| p == "inj").count() as f64;
                let proj = spent(&t0) + inj_secs / inj_n as f64 * (remaining_inj + PROJ_W_FULL * n_full + PROJ_W_ABL * n_abl + PROJ_W_FRONTIER * n_fr + PROJ_W_NULL * n_null);
                eprintln!("e2a: projection after {} injection jobs: {:.0} s total vs cap {}", inj_n, proj, cfg.cap_secs);
                if proj > cfg.cap_secs as f64 {
                    eprintln!("OVER BUDGET: projected {proj:.0} s > cap (owner decides; nothing more started)");
                    return Ok(EXIT_OVER_BUDGET);
                }
            }
        }
    }
    Ok(EXIT_DONE)
}

// ------------------------------------------------------------------------------------------------ gates
pub struct Gate<'a> {
    pub root: &'a Path,
    pub prereg: &'a Path,
    pub approval: &'a Path,
    pub data: &'a Path,
}
/// data files hashed into the prereg: (name in prereg, file in the data directory)
pub const DATA_FILES: [(&str, &str); 4] = [("off_H", "off_8a2ab9ba.parquet"), ("off_h0", "off_3dc10b54.parquet"), ("off_m2", "off_1c2d438c.parquet"), ("off_m1", "off_eac88dec.parquet")];
/// 0 = all gates pass. The approval file is checked FIRST (exit 4); the data files are not opened before every other gate passed.
pub fn gates(g: &Gate) -> (i32, String) {
    if !g.approval.exists() {
        return (EXIT_NO_APPROVAL, format!("refused: no approval file {}", g.approval.display()));
    }
    let text = match std::fs::read_to_string(g.prereg) {
        Ok(t) => t,
        Err(e) => return (EXIT_NOT_FROZEN, format!("refused: cannot read prereg {}: {e}", g.prereg.display())),
    };
    let p: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => return (EXIT_NOT_FROZEN, format!("refused: prereg is not JSON: {e}")),
    };
    if !p["status"].as_str().unwrap_or("").starts_with("FROZEN") {
        return (EXIT_NOT_FROZEN, "refused: prereg_e2a.json status is not FROZEN".into());
    }
    if p["params"] != params() {
        return (EXIT_NOT_FROZEN, "refused: prereg params differ from the compiled constants (code changed after freeze?)".into());
    }
    for (rel, h) in p["code_sha256"].as_object().cloned().unwrap_or_default() {
        match sha256_file(&g.root.join(&rel)) {
            Ok(x) if Some(x.as_str()) == h.as_str() => {}
            Ok(x) => return (EXIT_NOT_FROZEN, format!("refused: code sha256 mismatch for {rel}: {x}")),
            Err(e) => return (EXIT_NOT_FROZEN, format!("refused: cannot hash {rel}: {e}")),
        }
    }
    if p["code_sha256"].as_object().map(|m| m.is_empty()).unwrap_or(true) {
        return (EXIT_NOT_FROZEN, "refused: prereg lists no code_sha256".into());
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

pub fn write_verdict(results: &Path) -> Result<i32> {
    let recs = read_all(results)?;
    let rd = |n: &str| -> Option<Value> { std::fs::read_to_string(results.join(n)).ok().and_then(|t| serde_json::from_str(&t).ok()) };
    let v = score::score(&recs, rd("adjudication_e2a.json").as_ref(), rd("audit_sample_key.json").as_ref());
    std::fs::write(results.join("verdict_e2a.json"), serde_json::to_string_pretty(&v)?)?;
    Ok(match v["label"].as_str().unwrap_or("") {
        "INCOMPLETE" => EXIT_PARTIAL,
        "STOP-A" => EXIT_STOP,
        "INSTRUMENT-INVALID" => EXIT_INSTRUMENT,
        _ => EXIT_DONE,
    })
}
