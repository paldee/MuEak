use anyhow::{bail, Result};
use clap::{Parser, Subcommand};
use dc_cli::bench::{run_episode, Mode};
use dc_core::Decision;
use dc_engine::{check, Options};
use dc_gen::Scenario;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "dcert", version, about = "drift certificate: certify, repair or quarantine a new delivery of a table")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}
#[derive(Subcommand)]
enum Cmd {
    /// Compare a new delivery with the last accepted one. Exit code: 0 PASS, 10 REPAIR, 20 QUARANTINE, 2 error.
    Check {
        #[arg(long, alias = "ref")]
        old: String,
        #[arg(long)]
        new: String,
        /// key column shared by both deliveries (otherwise discovered)
        #[arg(long)]
        key: Option<String>,
        /// SQL file with the registered downstream queries (over reference column names)
        #[arg(long)]
        queries: Option<String>,
        /// table name the registered queries use
        #[arg(long, default_value = "batch")]
        qtable: String,
        #[arg(long)]
        out: PathBuf,
        /// where to write the repair view (REPAIR only); default: next to --out as repair.sql
        #[arg(long)]
        repair_sql: Option<PathBuf>,
        #[arg(long, default_value_t = 100)]
        m_min: u64,
        /// natural-mutation envelope used when no history is given
        #[arg(long, default_value_t = 0.0)]
        rho_plus: f64,
        /// JSON list of {old,new,key} previously accepted pairs used to calibrate the envelope
        #[arg(long)]
        history: Option<String>,
    },
    /// dcert-A: best-fit repair with named refusals + audit of undeclared changes. Exit code: 0 all PASS, 10 REPAIR, 20 any REFUSE, 2 error.
    CheckA {
        #[arg(long, alias = "ref")]
        old: String,
        #[arg(long)]
        new: String,
        #[arg(long)]
        key: String,
        /// JSON output ({"verdict":..., "audit":...}); the Markdown report goes to --report (default: same name, .md) and repair.sql next to it
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        report: Option<PathBuf>,
        #[arg(long)]
        repair_sql: Option<PathBuf>,
        /// edit clock column(s) for the audit (comma list; empty = no audit)
        #[arg(long, default_value = "last_modified_t", value_delimiter = ',')]
        edit_clock: Vec<String>,
        #[arg(long, default_value = "rev,last_updated_t", value_delimiter = ',')]
        other_clocks: Vec<String>,
        #[arg(long)]
        tau: Option<f64>,
        #[arg(long)]
        no_audit: bool,
        /// run the "naive + guards" arm instead of dcert-A
        #[arg(long)]
        guards_only: bool,
    },
    /// Generate one synthetic episode (reference / new / truth Parquet) of the E0 retail feed with an overlap window.
    Gen {
        #[arg(long)]
        dir: PathBuf,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// e.g. D2_unit_satang or D2
        #[arg(long)]
        scenario: String,
    },
    /// Run scenarios x seeds, print the decision matrix and write a JSON result file.
    Bench {
        #[arg(long)]
        dir: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 5)]
        seeds: u64,
        /// include out-of-algebra / envelope extras
        #[arg(long)]
        extras: bool,
    },
}

fn main() {
    match run() {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("dcert error: {e:#}");
            std::process::exit(2);
        }
    }
}

fn run() -> Result<i32> {
    match Cli::parse().cmd {
        Cmd::Check { old, new, key, queries, qtable, out, repair_sql, m_min, rho_plus, history } => {
            let mut o = Options::new(&old, &new);
            o.key = key;
            o.queries = queries;
            o.qtable = qtable;
            o.m_min = m_min;
            o.rho_default = rho_plus;
            o.history = history;
            let v = check(&o)?;
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::fs::write(&out, serde_json::to_string_pretty(&v)?)?;
            if let Some(sql) = &v.repair_sql {
                let p = repair_sql.unwrap_or_else(|| out.with_file_name("repair.sql"));
                std::fs::write(&p, sql)?;
                eprintln!("repair view written to {}", p.display());
            }
            println!("{:?}", v.batch.decision);
            for c in &v.columns {
                if c.decision != Decision::Pass || !c.flags.is_empty() {
                    println!("  {:<14} {:?} {}", c.column, c.decision, c.repair.as_ref().map(|r| r.description.clone()).or(c.reason.clone()).unwrap_or_default());
                }
            }
            Ok(v.batch.decision.exit_code())
        }
        Cmd::CheckA { old, new, key, out, report, repair_sql, edit_clock, other_clocks, tau, no_audit, guards_only } => {
            let edit_clock: Vec<String> = edit_clock.into_iter().filter(|s| !s.is_empty()).collect();
            let (v, _, code) = dc_cli::check_a::run(&dc_cli::check_a::CheckAArgs { old, new, key, out: out.clone(), report, repair_sql, edit_clock, other_clocks, tau, no_audit, guards_only })?;
            println!("{}", dc_cli::check_a::summary_line(&v, &out));
            for c in &v.columns {
                if c.decision != dc_engine::dcert_a::ADecision::Pass {
                    println!("  {:<24} {:?} {} {}", c.column, c.decision, c.class.map(|x| x.name()).unwrap_or(""), c.description);
                }
            }
            Ok(code)
        }
        Cmd::Gen { dir, seed, scenario } => {
            let s = match Scenario::parse(&scenario) {
                Some(s) => s,
                None => bail!("unknown scenario {scenario}"),
            };
            let p = dc_gen::generate(&dir, seed, s)?;
            println!("{}\n{}\n{}", p.reference.display(), p.new.display(), p.truth.display());
            Ok(0)
        }
        Cmd::Bench { dir, out, seeds, extras } => {
            let mut scen: Vec<Scenario> = Scenario::ALL12.to_vec();
            if extras {
                scen.extend(Scenario::EXTRAS);
            }
            let mut results = vec![];
            for mode in [Mode::Report, Mode::All] {
                for s in &scen {
                    for seed in 1..=seeds {
                        let (r, _) = run_episode(&dir, seed, *s, mode)?;
                        eprintln!("{:?} {} s{} -> {:?} (expected {:?}) {}", mode, r.scenario, seed, r.got, r.expected, if r.ok { "ok" } else { "MISMATCH" });
                        results.push(r);
                    }
                }
            }
            print_matrix(&results, &scen, seeds);
            let wrong = results.iter().filter(|r| r.wrong_repair).count();
            let bad = results.iter().filter(|r| !r.ok).count();
            let core_bad = results.iter().filter(|r| !r.ok && Scenario::ALL12.iter().any(|s| s.name() == r.scenario)).count();
            let summary = serde_json::json!({"episodes": results.len(), "mismatches": bad, "core12_mismatches": core_bad, "wrong_repairs": wrong, "seeds": seeds, "results": results});
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::fs::write(&out, serde_json::to_string_pretty(&summary)?)?;
            println!("\nepisodes={} mismatches={} (core12: {}) wrong_repairs={}", results.len(), bad, core_bad, wrong);
            Ok(if bad == 0 { 0 } else { 1 })
        }
    }
}

fn print_matrix(results: &[dc_cli::bench::EpisodeResult], scen: &[Scenario], seeds: u64) {
    for mode in [Mode::Report, Mode::All] {
        println!("\n=== mode {:?} (decision per seed: P=PASS R=REPAIR Q=QUARANTINE; lowercase-x = differs from intended) ===", mode);
        println!("{:<22} {:<12} {}", "scenario", "intended", (1..=seeds).map(|s| format!("s{s}")).collect::<Vec<_>>().join("  "));
        for s in scen {
            let rs: Vec<&dc_cli::bench::EpisodeResult> = results.iter().filter(|r| r.mode == mode && r.scenario == s.name()).collect();
            let ch = |d: Decision| match d { Decision::Pass => 'P', Decision::Repair => 'R', Decision::Quarantine => 'Q' };
            let cells: Vec<String> = rs.iter().map(|r| if r.ok { format!(" {}", ch(r.got)) } else { format!("x{}", ch(r.got)) }).collect();
            println!("{:<22} {:<12} {}", s.name(), format!("{:?}", rs[0].expected), cells.join("  "));
        }
    }
}
