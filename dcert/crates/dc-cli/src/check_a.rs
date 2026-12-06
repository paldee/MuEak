//! `dcert check-a`: dcert-A verdict (JSON + Markdown report + repair view) and, when an edit clock is available, the audit of undeclared changes.
use anyhow::Result;
use dc_engine::audit::{audit, AuditCfg, AuditReport};
use dc_engine::dcert_a::{check_a, AOptions, AResult, Mode};
use dc_engine::report::markdown;
use std::path::{Path, PathBuf};

pub struct CheckAArgs {
    pub old: String,
    pub new: String,
    pub key: String,
    pub out: PathBuf,
    pub report: Option<PathBuf>,
    pub repair_sql: Option<PathBuf>,
    pub edit_clock: Vec<String>,
    pub other_clocks: Vec<String>,
    pub tau: Option<f64>,
    pub no_audit: bool,
    /// the "naive + guards" arm instead of dcert-A (ablation / comparison)
    pub guards_only: bool,
}

/// Returns (verdict, audit, exit code: 0 all PASS, 10 REPAIR, 20 REFUSE).
pub fn run(a: &CheckAArgs) -> Result<(AResult, Option<AuditReport>, i32)> {
    let mut o = AOptions::new(&a.old, &a.new, &a.key);
    if let Some(t) = a.tau {
        o.params.tau = t;
    }
    if a.guards_only {
        o.mode = Mode::NaiveGuards;
    }
    let v = check_a(&o)?;
    let aud = if a.no_audit || a.edit_clock.is_empty() {
        None
    } else {
        let mut cfg = AuditCfg::off(&a.key);
        cfg.edit_clock = a.edit_clock.clone();
        cfg.other_clocks = a.other_clocks.clone();
        match audit(&a.old, &a.new, &cfg) {
            Ok(r) => Some(r),
            Err(e) => {
                eprintln!("audit skipped: {e:#}");
                None
            }
        }
    };
    if let Some(p) = a.out.parent() {
        std::fs::create_dir_all(p)?;
    }
    let doc = serde_json::json!({"verdict": v, "audit": aud});
    std::fs::write(&a.out, serde_json::to_string_pretty(&doc)?)?;
    let md_path = a.report.clone().unwrap_or_else(|| a.out.with_extension("md"));
    std::fs::write(&md_path, markdown(&v, aud.as_ref()))?;
    if let Some(sql) = &v.repair_sql {
        let p = a.repair_sql.clone().unwrap_or_else(|| a.out.with_file_name("repair.sql"));
        std::fs::write(&p, sql)?;
    }
    let code = v.exit_code();
    Ok((v, aud, code))
}

pub fn summary_line(v: &AResult, out: &Path) -> String {
    format!("dcert-A: {} PASS, {} REPAIR, {} REFUSE; report {}", v.count(dc_engine::dcert_a::ADecision::Pass), v.count(dc_engine::dcert_a::ADecision::Repair), v.count(dc_engine::dcert_a::ADecision::Refuse), out.display())
}
