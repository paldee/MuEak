//! E1 runner: approval + freeze gates, resumable job chain, budget guard, scoring hand-off.
//! Exit codes: 0 done, 2 usage / tests, 3 partial (rerun resumes), 4 no approval file, 5 not frozen / hash or params mismatch,
//! 6 projected over the CPU budget (nothing more started), 7 instrument invalid (controls failed), 42 STOP (hard cap reached, or a KILL criterion fired in `score`).
use super::eval::*;
use super::eval::run_inj_ex;
use super::inject::{specs_for_seed, Spec};
use super::sha256::sha256_file;
use super::*;
use anyhow::{Context, Result};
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
pub const EXIT_INVALID: i32 = 7;
pub const EXIT_STOP: i32 = 42;

#[derive(Clone, Debug)]
pub enum Job {
    E0(u64, dc_gen::Scenario),
    Null(u64),
    Inj(Spec),
    Abl(Spec),
    /// full-width arm (all 33 columns)
    Full(Spec),
}
impl Job {
    pub fn id(&self) -> String {
        match self {
            Job::E0(s, sc) => format!("e0|{}|s{s}", sc.name()),
            Job::Null(s) => format!("null|s{s}"),
            Job::Inj(sp) => sp.id(),
            Job::Abl(sp) => format!("abl|{}", sp.id()),
            Job::Full(sp) => format!("full|{}", sp.id()),
        }
    }
}
pub fn plan(phases: &[&str]) -> Vec<(String, Job)> {
    let mut v = vec![];
    for ph in phases {
        match *ph {
            "e0" => {
                for seed in 1..=SEEDS {
                    for sc in dc_gen::Scenario::ALL12 {
                        v.push(("e0".to_string(), Job::E0(seed, sc)));
                    }
                }
            }
            "null" => {
                for seed in 1..=SEEDS {
                    v.push(("null".to_string(), Job::Null(seed)));
                }
            }
            "inj" => {
                for seed in 1..=SEEDS {
                    for sp in specs_for_seed(seed) {
                        v.push(("inj".to_string(), Job::Inj(sp)));
                    }
                }
            }
            "full" => {
                for seed in 1..=FULL_WIDTH_SEEDS {
                    for sp in specs_for_seed(seed) {
                        v.push(("full".to_string(), Job::Full(sp)));
                    }
                }
            }
            "abl" => {
                for seed in 1..=ABLATION_SEEDS {
                    for sp in specs_for_seed(seed) {
                        v.push(("abl".to_string(), Job::Abl(sp)));
                    }
                }
            }
            _ => {}
        }
    }
    v
}

pub fn execute(ctx: &Ctx, job: &Job) -> Result<Value> {
    match job {
        Job::E0(seed, sc) => run_e0(&ctx.work, *seed, *sc),
        Job::Null(seed) => run_null(ctx, *seed),
        Job::Inj(sp) => run_inj(ctx, sp, false, true),
        Job::Abl(sp) => run_inj(ctx, sp, true, false),
        Job::Full(sp) => run_inj_ex(ctx, sp, false, true, true),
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
    /// (k, n): run only the jobs whose index in the plan is k modulo n (parallel shard processes, each with its own jsonl and work dir)
    pub shard: Option<(usize, usize)>,
}
/// every record of every `episodes*.jsonl` in `dir` (all shards), first occurrence of a (kind, id) wins
pub fn read_all(dir: &Path) -> Result<Vec<Value>> {
    let mut files: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with("episodes") && n.ends_with(".jsonl")).unwrap_or(false)).collect(),
        Err(_) => vec![],
    };
    files.sort();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut out = vec![];
    for f in files {
        for r in score::read_jsonl(&f)? {
            if seen.insert((r["kind"].as_str().unwrap_or("").to_string(), r["id"].as_str().unwrap_or("").to_string())) {
                out.push(r);
            }
        }
    }
    Ok(out)
}
/// Resumable chain. Returns the exit code.
pub fn run_chain(ctx: &Ctx, cfg: &RunCfg) -> Result<i32> {
    let phases: Vec<&str> = cfg.phases.iter().map(|s| s.as_str()).collect();
    let jobs: Vec<(String, Job)> = plan(&phases).into_iter().enumerate().filter(|(i, _)| cfg.shard.map(|(k, n)| i % n == k).unwrap_or(true)).map(|(_, j)| j).collect();
    let prior = if cfg.jsonl.exists() { score::read_jsonl(&cfg.jsonl)? } else { vec![] };
    // finished ids are taken from ALL shard files of the results directory, so a job is never repeated even if the shard count changes between invocations
    let everything = match cfg.jsonl.parent() { Some(d) => read_all(d)?, None => prior.clone() };
    let done: HashSet<String> = everything.iter().filter_map(|r| r["id"].as_str().map(|s| s.to_string()).map(|id| if r["kind"] == "inj_abl" { format!("abl|{id}") } else if r["kind"] == "inj_full" { format!("full|{id}") } else { id })).collect();
    // the cap is CUMULATIVE over resumed invocations: time already spent on finished jobs counts (review R-08)
    let prior_secs: f64 = prior.iter().filter_map(|r| r["job_secs"].as_f64()).sum();
    let todo: Vec<&(String, Job)> = jobs.iter().filter(|(_, j)| !done.contains(&j.id())).collect();
    eprintln!("e1: {} planned, {} done, {} to run", jobs.len(), jobs.len() - todo.len(), todo.len());
    if let Some(p) = cfg.jsonl.parent() {
        std::fs::create_dir_all(p)?;
    }
    let t0 = Instant::now();
    let (mut ran, mut inj_secs, mut inj_n) = (0usize, 0.0f64, 0usize);
    let n_abl_todo = todo.iter().filter(|(p, _)| p == "abl").count();
    let n_full_todo = todo.iter().filter(|(p, _)| p == "full").count();
    let spent = |t0: &Instant| prior_secs + t0.elapsed().as_secs_f64();
    for (idx, (phase, job)) in todo.iter().enumerate() {
        if spent(&t0) >= cfg.cap_secs as f64 {
            eprintln!("STOP: cumulative CPU cap {} s reached ({:.0} s in earlier invocations, {} jobs now); a rerun will stop again: raising the cap is an owner decision", cfg.cap_secs, prior_secs, ran);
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
                let remaining_inj = todo.iter().skip(idx + 1).filter(|(p, _)| p == "inj").count();
                let proj = spent(&t0) + inj_secs / inj_n as f64 * (remaining_inj as f64 + PROJ_W_ABL * n_abl_todo as f64 + PROJ_W_FULL * n_full_todo as f64);
                eprintln!("e1: projection after {} injection jobs: {:.0} s total vs cap {}", inj_n, proj, cfg.cap_secs);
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
    pub root: &'a Path, // dcert/ directory
    pub prereg: &'a Path,
    pub approval: &'a Path,
    pub data: &'a Path,
}
/// 0 = all gates pass. The approval file is checked FIRST (exit 4), then freeze / params / code hashes / data hashes (exit 5).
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
        return (EXIT_NOT_FROZEN, "refused: prereg_e1.json status is not FROZEN".into());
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
    for (name, file) in [("off_h0", "off_h0.parquet"), ("off_a", "off_a.parquet"), ("off_b", "off_b.parquet")] {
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
    let adj_p = results.join("adjudication_e1.json");
    let adj: Option<Value> = if adj_p.exists() { Some(serde_json::from_str(&std::fs::read_to_string(&adj_p)?)?) } else { None };
    let v = score::score(&recs, adj.as_ref());
    std::fs::write(results.join("verdict_e1.json"), serde_json::to_string_pretty(&v)?)?;
    Ok(match v["label"].as_str().unwrap_or("") {
        "INCOMPLETE" => EXIT_PARTIAL,
        "INSTRUMENT-INVALID" => EXIT_INVALID,
        "STOP" => EXIT_STOP,
        _ => EXIT_DONE,
    })
}
