//! `dcert-e2a`: the E2-A (dcert-A kill test) runner. Subcommands: run (gated), score, plan, params, hashes, selftest (synthetic only).
//! The holdout H is opened only by `run`, after the approval file, the FROZEN prereg and all hashes passed.
use anyhow::{bail, Result};
use clap::{Parser, Subcommand};
use dc_cli::e1::sha256::sha256_file;
use dc_cli::e2a::runner::*;
use dc_cli::e2a::{frontier_specs, params};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "dcert-e2a", about = "E2-A evaluation runner (refuses without results/a/e2a/APPROVED_e2a and a FROZEN prereg_e2a.json)")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}
#[derive(Subcommand)]
enum Cmd {
    /// run the frozen chain (resumable). Needs APPROVED_e2a, FROZEN prereg, matching hashes and DCERT_E2A_LOCKED=1 (set by scripts/run_e2a.sh under the cpucompute lock)
    Run {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long, default_value = "../prereg_e2a.json")]
        prereg: PathBuf,
        #[arg(long, default_value = "results/a/e2a")]
        results: PathBuf,
        #[arg(long, default_value = "data/a")]
        data: PathBuf,
        /// comma list of phases: audit,null,inj,full,abl,frontier
        #[arg(long, default_value = "audit,null,inj,full,abl,frontier")]
        phases: String,
        #[arg(long)]
        max_jobs: Option<usize>,
        /// k/n: run shard k of n; own jsonl (episodes.s<k>of<n>.jsonl) and work dir; no scoring (run `score` after all shards)
        #[arg(long)]
        shard: Option<String>,
    },
    /// compute verdict_e2a.json from the episode files (needs no approval; reads jsonl only)
    Score {
        #[arg(long, default_value = "results/a/e2a")]
        results: PathBuf,
    },
    Plan,
    Params,
    Hashes {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        files: Vec<String>,
    },
    /// miniature end-to-end run on SYNTHETIC data in --work (no approval; never touches results/a)
    Selftest {
        #[arg(long)]
        work: PathBuf,
        #[arg(long, default_value_t = 20000)]
        rows: i64,
        #[arg(long, default_value_t = 4)]
        jobs: usize,
    },
}

fn main() {
    match run() {
        Ok(c) => std::process::exit(c),
        Err(e) => {
            eprintln!("dcert-e2a error: {e:#}");
            std::process::exit(2);
        }
    }
}

fn run() -> Result<i32> {
    match Cli::parse().cmd {
        Cmd::Run { root, prereg, results, data, phases, max_jobs, shard } => {
            let approval = results.join("APPROVED_e2a");
            let (code, msg) = gates(&Gate { root: &root, prereg: &prereg, approval: &approval, data: &data });
            if code != 0 {
                eprintln!("{msg}");
                return Ok(code);
            }
            if std::env::var("DCERT_E2A_LOCKED").ok().as_deref() != Some("1") {
                eprintln!("refused: run through scripts/run_e2a.sh (nice -n 15 flock cpucompute.lock); DCERT_E2A_LOCKED=1 missing");
                return Ok(EXIT_USAGE);
            }
            let shard: Option<(usize, usize)> = match &shard {
                Some(s) => match s.split_once('/').and_then(|(k, n)| Some((k.parse::<usize>().ok()?, n.parse::<usize>().ok()?))) {
                    Some((k, n)) if n >= 1 && k < n => Some((k, n)),
                    _ => bail!("--shard must be k/n with k < n"),
                },
                None => None,
            };
            let (work, jsonl) = match shard {
                Some((k, n)) => (results.join("work").join(format!("s{k}of{n}")), results.join(format!("episodes.s{k}of{n}.jsonl"))),
                None => (results.join("work"), results.join("episodes.jsonl")),
            };
            let f = |n: &str| data.join(n);
            let ctx = Ctx2 { work, results: results.clone(), old: f(dc_cli::e2a::runner::DATA_FILES[0].1), new: f(dc_cli::e2a::runner::DATA_FILES[1].1), calib_old: f(dc_cli::e2a::runner::DATA_FILES[2].1), calib_new: f(dc_cli::e2a::runner::DATA_FILES[3].1) };
            let c = run_chain(&ctx, &RunCfg { jsonl, cap_secs: dc_cli::e2a::CAP_SECS, max_jobs, phases: phases.split(',').map(String::from).collect(), shard })?;
            if c == EXIT_DONE && shard.is_none() {
                return write_verdict(&results);
            }
            Ok(c)
        }
        Cmd::Score { results } => write_verdict(&results),
        Cmd::Plan => {
            for ph in ["audit", "null", "inj", "full", "abl", "frontier"] {
                println!("{ph}: {}", plan(&[ph]).len());
            }
            println!("frontier specs per seed: {}", frontier_specs(1).len());
            Ok(0)
        }
        Cmd::Params => {
            println!("{}", serde_json::to_string_pretty(&params())?);
            Ok(0)
        }
        Cmd::Hashes { root, files } => {
            let m: serde_json::Map<String, serde_json::Value> = files.iter().map(|f| (f.clone(), serde_json::json!(sha256_file(&root.join(f)).unwrap_or_else(|e| format!("ERROR {e}"))))).collect();
            println!("{}", serde_json::to_string_pretty(&m)?);
            Ok(0)
        }
        Cmd::Selftest { work, rows, jobs } => {
            let (a, b, h0) = dc_cli::e1::synth::write_synth(&work.join("data"), rows)?;
            let ctx = Ctx2 { work: work.join("work"), results: work.join("results"), old: a.clone(), new: b, calib_old: h0, calib_new: a };
            let jsonl = work.join("episodes.jsonl");
            let _ = std::fs::remove_file(&jsonl);
            let mut js: Vec<Job> = vec![Job::Null(1), Job::Audit];
            for s in dc_cli::e1::inject::specs_for_seed(1).into_iter().take(jobs) {
                js.push(Job::Inj(s.clone()));
                js.push(Job::Abl(s.clone()));
                js.push(Job::Full(s));
            }
            for (i, s) in frontier_specs(1).into_iter().take(jobs).enumerate() {
                js.push(Job::Frontier(s, 100, if i % 2 == 0 { 0 } else { 20 }));
            }
            let mut n = 0;
            for j in js {
                let tj = std::time::Instant::now();
                let mut rec = execute(&ctx, &j)?;
                // synthetic timing only (never evidence): lets the reviewer size the budget weights without touching real data
                rec["job_secs"] = serde_json::json!(tj.elapsed().as_secs_f64());
                eprintln!("selftest {} {:.2} s", j.id(), tj.elapsed().as_secs_f64());
                use std::io::Write;
                writeln!(std::fs::OpenOptions::new().create(true).append(true).open(&jsonl)?, "{}", serde_json::to_string(&rec)?)?;
                n += 1;
            }
            println!("selftest: {n} synthetic jobs written to {}", jsonl.display());
            Ok(0)
        }
    }
}
