//! `dcert-e1`: the E1 (milestone M2) runner. Subcommands: run (gated), score, plan, hashes, tlc-schema, selftest (synthetic only).
use anyhow::{bail, Result};
use clap::{Parser, Subcommand};
use dc_cli::e1::eval::Ctx;
use dc_cli::e1::runner::*;
use dc_cli::e1::{params, sha256::sha256_file, synth};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "dcert-e1", about = "E1 real-data evaluation runner (refuses without results/e1/APPROVED_e1 and a FROZEN prereg)")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}
#[derive(Subcommand)]
enum Cmd {
    /// run the frozen chain (resumable). Needs APPROVED_e1, FROZEN prereg, matching hashes, and DCERT_E1_LOCKED=1 (set by scripts/run_e1.sh under the cpucompute lock)
    Run {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long, default_value = "../prereg_e1.json")]
        prereg: PathBuf,
        #[arg(long, default_value = "results/e1")]
        results: PathBuf,
        #[arg(long, default_value = "data/e1")]
        data: PathBuf,
        /// comma list of phases: e0,null,inj,full,abl
        #[arg(long, default_value = "e0,null,inj,full,abl")]
        phases: String,
        #[arg(long)]
        max_jobs: Option<usize>,
        /// k/n: run shard k of n (jobs with plan index k mod n); own jsonl (episodes.s<k>of<n>.jsonl) and work dir; no scoring (run `score` after all shards)
        #[arg(long)]
        shard: Option<String>,
    },
    /// compute verdict_e1.json from episodes.jsonl (CPU-trivial; needs no approval)
    Score {
        #[arg(long, default_value = "results/e1")]
        results: PathBuf,
    },
    /// print the planned job counts
    Plan,
    /// print the compiled design constants as JSON (mirrored in prereg_e1.json -> params)
    Params,
    /// print sha256 of each file (relative to --root) as JSON, for the prereg code_sha256 block
    Hashes {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        files: Vec<String>,
    },
    /// real TLC schema evolution from data/e1/tlc/manifest.json -> results/e1/tlc_schema_diff.json (descriptive; no witnesses exist, never pooled)
    TlcSchema {
        #[arg(long, default_value = "data/e1/tlc/manifest.json")]
        manifest: PathBuf,
        #[arg(long, default_value = "results/e1/tlc_schema_diff.json")]
        out: PathBuf,
    },
    /// miniature end-to-end run on SYNTHETIC data in --work (no approval needed; never writes to results/e1)
    Selftest {
        #[arg(long)]
        work: PathBuf,
        #[arg(long, default_value_t = 20000)]
        rows: i64,
        /// only the first N injection jobs of seed 1 (plus null seed 1)
        #[arg(long, default_value_t = 6)]
        jobs: usize,
    },
}

fn main() {
    match run() {
        Ok(c) => std::process::exit(c),
        Err(e) => {
            eprintln!("dcert-e1 error: {e:#}");
            std::process::exit(2);
        }
    }
}

fn run() -> Result<i32> {
    match Cli::parse().cmd {
        Cmd::Run { root, prereg, results, data, phases, max_jobs, shard } => {
            let approval = results.join("APPROVED_e1");
            let (code, msg) = gates(&Gate { root: &root, prereg: &prereg, approval: &approval, data: &data });
            if code != 0 {
                eprintln!("{msg}");
                return Ok(code);
            }
            if std::env::var("DCERT_E1_LOCKED").ok().as_deref() != Some("1") {
                eprintln!("refused: run through scripts/run_e1.sh (nice -n 15 flock cpucompute.lock); DCERT_E1_LOCKED=1 missing");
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
            let ctx = Ctx { work, a: data.join("off_a.parquet"), b: data.join("off_b.parquet"), h0: data.join("off_h0.parquet") };
            let c = run_chain(&ctx, &RunCfg { jsonl, cap_secs: dc_cli::e1::CAP_SECS, max_jobs, phases: phases.split(',').map(String::from).collect(), shard })?;
            if c == EXIT_DONE && shard.is_none() {
                return write_verdict(&results);
            }
            Ok(c)
        }
        Cmd::Score { results } => write_verdict(&results),
        Cmd::Plan => {
            for ph in ["e0", "null", "inj", "full", "abl"] {
                println!("{ph}: {}", plan(&[ph]).len());
            }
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
        Cmd::TlcSchema { manifest, out } => {
            let m: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&manifest)?)?;
            let mut keys: Vec<&String> = m.as_object().map(|o| o.keys().collect()).unwrap_or_default();
            keys.sort();
            let mut diffs = vec![];
            for w in keys.windows(2) {
                let (a, b) = (&m[w[0]]["schema"], &m[w[1]]["schema"]);
                let cols = |s: &serde_json::Value| -> Vec<(String, String)> { s.as_array().cloned().unwrap_or_default().iter().map(|x| (x[0].as_str().unwrap_or("").to_string(), x[1].as_str().unwrap_or("").to_string())).collect() };
                let (ca, cb) = (cols(a), cols(b));
                let added: Vec<&String> = cb.iter().filter(|c| !ca.iter().any(|d| d.0 == c.0)).map(|c| &c.0).collect();
                let removed: Vec<&String> = ca.iter().filter(|c| !cb.iter().any(|d| d.0 == c.0)).map(|c| &c.0).collect();
                let retyped: Vec<String> = cb.iter().filter_map(|c| ca.iter().find(|d| d.0 == c.0 && d.1 != c.1).map(|d| format!("{}: {} -> {}", c.0, d.1, c.1))).collect();
                let case_renames: Vec<String> = removed.iter().flat_map(|r| added.iter().filter(move |a| a.to_lowercase() == r.to_lowercase()).map(move |a| format!("{r} -> {a}"))).collect();
                diffs.push(serde_json::json!({"from": w[0], "to": w[1], "added": added, "removed": removed, "retyped": retyped, "case_only_renames": case_renames}));
            }
            let doc = serde_json::json!({"note": "real, documented-by-file schema evolution of the TLC yellow feed; no row key exists, so tier A (witnesses) is unavailable: reported separately, never pooled with injected positives", "pairs": diffs});
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::fs::write(&out, serde_json::to_string_pretty(&doc)?)?;
            Ok(0)
        }
        Cmd::Selftest { work, rows, jobs } => {
            let (a, b, h0) = synth::write_synth(&work.join("data"), rows)?;
            let ctx = Ctx { work: work.join("work"), a, b, h0 };
            let jsonl = work.join("episodes.jsonl");
            let _ = std::fs::remove_file(&jsonl);
            // synthetic miniature: null seed 1 + the first `jobs` injection jobs of seed 1 (primary and ablations)
            let mut n = 0;
            for j in std::iter::once(Job::Null(1)).chain(dc_cli::e1::inject::specs_for_seed(1).into_iter().take(jobs).flat_map(|s| [Job::Inj(s.clone()), Job::Full(s.clone()), Job::Abl(s)])) {
                let mut rec = execute(&ctx, &j)?;
                rec["job_secs"] = serde_json::json!(0.0);
                use std::io::Write;
                writeln!(std::fs::OpenOptions::new().create(true).append(true).open(&jsonl)?, "{}", serde_json::to_string(&rec)?)?;
                n += 1;
            }
            println!("selftest: {n} synthetic jobs written to {} (params hash {})", jsonl.display(), dc_cli::e1::sha256::sha256_bytes(params().to_string().as_bytes()));
            if n == 0 {
                bail!("no jobs");
            }
            Ok(0)
        }
    }
}
