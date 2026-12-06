//! `dcert-meas`: the MEAS-A runner (undeclared-change measurement over four OFF pairs; never the holdout). Gated like E1 / E2-A.
use anyhow::Result;
use clap::{Parser, Subcommand};
use dc_cli::e1::sha256::sha256_file;
use dc_cli::meas::*;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "dcert-meas", about = "MEAS-A runner (refuses without results/a/meas/APPROVED_meas_a and a FROZEN prereg_meas_a.json)")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}
#[derive(Subcommand)]
enum Cmd {
    Run {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long, default_value = "../prereg_meas_a.json")]
        prereg: PathBuf,
        #[arg(long, default_value = "results/a/meas")]
        results: PathBuf,
        #[arg(long, default_value = "data/a")]
        data: PathBuf,
        #[arg(long)]
        max_jobs: Option<usize>,
    },
    /// write sample files + verdict from pairs.jsonl (no approval; reads results only)
    Score {
        #[arg(long, default_value = "results/a/meas")]
        results: PathBuf,
    },
    Params,
    Hashes {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        files: Vec<String>,
    },
}
fn main() {
    match run() {
        Ok(c) => std::process::exit(c),
        Err(e) => {
            eprintln!("dcert-meas error: {e:#}");
            std::process::exit(2);
        }
    }
}
fn run() -> Result<i32> {
    match Cli::parse().cmd {
        Cmd::Run { root, prereg, results, data, max_jobs } => {
            let (code, msg) = gates(&Gate { root: &root, prereg: &prereg, approval: &results.join("APPROVED_meas_a"), data: &data });
            if code != 0 {
                eprintln!("{msg}");
                return Ok(code);
            }
            if std::env::var("DCERT_MEAS_LOCKED").ok().as_deref() != Some("1") {
                eprintln!("refused: run through scripts/run_meas_a.sh (nice -n 15 flock cpucompute.lock); DCERT_MEAS_LOCKED=1 missing");
                return Ok(EXIT_USAGE);
            }
            let c = run_chain(&data, &RunCfg { jsonl: results.join("pairs.jsonl"), cap_secs: CAP_SECS, max_jobs })?;
            if c == EXIT_DONE {
                return write_outputs(&results);
            }
            Ok(c)
        }
        Cmd::Score { results } => write_outputs(&results),
        Cmd::Params => {
            println!("{}", serde_json::to_string_pretty(&params())?);
            Ok(0)
        }
        Cmd::Hashes { root, files } => {
            let m: serde_json::Map<String, serde_json::Value> = files.iter().map(|f| (f.clone(), serde_json::json!(sha256_file(&root.join(f)).unwrap_or_else(|e| format!("ERROR {e}"))))).collect();
            println!("{}", serde_json::to_string_pretty(&m)?);
            Ok(0)
        }
    }
}
