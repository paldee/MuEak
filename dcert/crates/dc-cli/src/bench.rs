//! Episode harness used by `dcert bench`, the integration tests and scripts/m1_acceptance.sh.
use anyhow::Result;
use dc_core::{Decision, Verdict};
use dc_engine::{check, pipeline::report_on_view, Options};
use dc_gen::{generate, make_pair, write_table, Scenario};
use dc_io::{Db, Source};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub const REPORT_SQL: &str = "select strftime(order_date,'%Y-%m') m, sum(price*qty) rev from batch\n where order_date between DATE '2025-01-01' and DATE '2025-12-31' and cast(status_code as varchar) in ('1','2') group by 1;\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Mode {
    Report,
    All,
}

pub fn expected(s: Scenario, mode: Mode) -> Decision {
    use Decision::*;
    match s {
        Scenario::D0 | Scenario::H1 | Scenario::H2 | Scenario::RV1 => Pass,
        Scenario::D1 | Scenario::D2 | Scenario::D3 | Scenario::D4 | Scenario::D5 | Scenario::D6 | Scenario::D8 | Scenario::RV2 => Repair,
        Scenario::D7 => if mode == Mode::Report { Pass } else { Quarantine },
        Scenario::D9 | Scenario::H1u | Scenario::O1 | Scenario::O2 | Scenario::O3 | Scenario::O4 | Scenario::RV0 => Quarantine,
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct EpisodeResult {
    pub scenario: String,
    pub seed: u64,
    pub mode: Mode,
    pub expected: Decision,
    pub got: Decision,
    pub ok: bool,
    /// REPAIR decided but the repaired view does not reproduce the truth report exactly
    pub wrong_repair: bool,
    pub report_equal: Option<bool>,
    pub table_equal: Option<bool>,
    pub repaired_columns: Vec<String>,
    pub quarantined_columns: Vec<String>,
    pub diagnosis: String,
    pub seconds: f64,
}

pub fn write_queries(dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let p = dir.join("report.sql");
    std::fs::write(&p, REPORT_SQL)?;
    Ok(p)
}

/// History file: three clean accepted pairs with the same natural revision rate (for RV scenarios).
pub fn write_history(dir: &Path, seed: u64) -> Result<PathBuf> {
    let mut entries = vec![];
    for i in 0..3u64 {
        let p = make_pair(seed + 10_000 + i, Scenario::RV1);
        let (a, b) = (dir.join(format!("hist_{seed}_{i}_old.parquet")), dir.join(format!("hist_{seed}_{i}_new.parquet")));
        write_table(&p.reference, &a)?;
        write_table(&p.truth, &b)?;
        entries.push(serde_json::json!({"old": a.display().to_string(), "new": b.display().to_string(), "key": "order_id"}));
    }
    let h = dir.join(format!("history_{seed}.json"));
    std::fs::write(&h, serde_json::to_string_pretty(&entries)?)?;
    Ok(h)
}

pub fn run_episode(dir: &Path, seed: u64, scen: Scenario, mode: Mode) -> Result<(EpisodeResult, Verdict)> {
    let t0 = std::time::Instant::now();
    let paths = generate(dir, seed, scen)?;
    let qfile = write_queries(dir)?;
    let mut o = Options::new(&paths.reference.display().to_string(), &paths.new.display().to_string());
    if mode == Mode::Report {
        o.queries = Some(qfile.display().to_string());
    }
    if matches!(scen, Scenario::RV1 | Scenario::RV2) {
        o.history = Some(write_history(dir, seed)?.display().to_string());
    }
    let v = check(&o)?;
    let got = v.batch.decision;
    let (mut report_equal, mut table_equal) = (None, None);
    if got == Decision::Repair {
        if let Some(sql) = &v.repair_sql {
            let db = Db::open_mem()?;
            let tsrc = Source::parse(&paths.truth.display().to_string())?;
            let queries = vec![REPORT_SQL.trim().trim_end_matches(';').to_string(), "SELECT * FROM batch".to_string()];
            let rep = report_on_view(&db, sql, "batch__repaired", "batch", &queries)?;
            let truth = report_on_view(&db, &format!("CREATE OR REPLACE VIEW truthv AS SELECT * FROM {};", tsrc.from_expr()), "truthv", "batch", &queries)?;
            report_equal = Some(rep[0] == truth[0]);
            table_equal = Some(rep[1] == truth[1]);
        }
    }
    let wrong_repair = got == Decision::Repair && report_equal != Some(true);
    let exp = expected(scen, mode);
    let diagnosis = v
        .columns
        .iter()
        .filter(|c| c.decision != Decision::Pass || !c.flags.is_empty())
        .map(|c| match (&c.repair, &c.reason) {
            (Some(r), _) => format!("{}: {}", c.column, r.description),
            (None, Some(r)) => format!("{}: {}", c.column, r),
            _ => c.column.clone(),
        })
        .collect::<Vec<_>>()
        .join(" | ");
    let r = EpisodeResult {
        scenario: scen.name().into(), seed, mode, expected: exp, got, ok: exp == got && !wrong_repair, wrong_repair, report_equal, table_equal,
        repaired_columns: v.batch.repaired_columns.clone(), quarantined_columns: v.batch.quarantined_columns.clone(), diagnosis, seconds: t0.elapsed().as_secs_f64(),
    };
    Ok((r, v))
}
