//! The arms of E2-A and scorer v2.
//!
//! Scorer v2 (PLAN_A section 4; fixes the KILL-2 mismatch of the E1 post-mortem 1.5). An episode arm is WRONG iff
//!   (a) ANY column with decision REPAIR differs from the truth column on the whole new batch (exact DECIMAL(24,6) comparison), OR
//!   (b) at least one column is REPAIR and any registered query differs from the truth, OR
//!   (c) a multi-column injection unit (swap) has some but not all of its columns REPAIR (half-repaired swap).
//! Every arm is judged the same way (dcert-A, E1-dcert, both naive tau arms, naive + guards).
use super::episode::Episode;
use crate::e1::eval::{judge, Truth};
use crate::e1::{KEY, M_MIN};
use anyhow::Result;
use dc_core::{quote_ident, Decision, Kind};
use dc_engine::dcert_a::{check_a, ADecision, AOptions, AResult, Mode};
use dc_engine::naive::{naive_check_multi, NaiveDecision, NaiveResult};
use dc_engine::{check_ex, Ablate, Options};
use dc_io::Db;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Instant;

/// pure core of scorer v2. `unit`: the injected columns (a swap has 2), `repaired`: every column with decision REPAIR,
/// `mismatch`: (column, rows differing from truth) for the repaired columns, `q_equal`: registered queries equal the truth (None: nothing repaired).
pub fn wrong_v2(unit: &[String], repaired: &[String], mismatch: &[(String, i64)], q_equal: Option<bool>) -> (bool, Vec<String>) {
    let mut why = vec![];
    for (c, n) in mismatch {
        if *n > 0 && repaired.contains(c) {
            why.push(format!("column {c} repaired but {n} rows differ from the truth"));
        }
    }
    if !repaired.is_empty() && q_equal == Some(false) {
        why.push("a registered query differs from the truth while a column is repaired".into());
    }
    if unit.len() > 1 {
        let n = unit.iter().filter(|c| repaired.contains(c)).count();
        if n > 0 && n < unit.len() {
            why.push(format!("half-repaired unit: {n} of {} columns repaired", unit.len()));
        }
    }
    (!why.is_empty(), why)
}

/// one arm's raw output reduced to what the scorer needs
pub struct ArmOut {
    /// (column, "PASS" | "REPAIR" | "REFUSE" | "ALERT" | "QUARANTINE", refusal class)
    pub cols: Vec<(String, String, String)>,
    pub repair_sql: Option<String>,
    pub secs: f64,
    /// the view the arm's repaired table is judged on (E1-dcert evaluates its own eval view)
    pub eval_view: Option<String>,
}
impl ArmOut {
    pub fn repaired(&self) -> Vec<String> {
        self.cols.iter().filter(|c| c.1 == "REPAIR").map(|c| c.0.clone()).collect()
    }
}

pub fn from_dcert_a(r: &AResult, secs: f64) -> ArmOut {
    ArmOut {
        cols: r
            .columns
            .iter()
            .map(|c| {
                let d = match c.decision {
                    ADecision::Pass => "PASS",
                    ADecision::Repair => "REPAIR",
                    ADecision::Refuse => "REFUSE",
                };
                (c.column.clone(), d.to_string(), c.class.map(|x| x.name().to_string()).unwrap_or_default())
            })
            .collect(),
        repair_sql: r.repair_sql.clone(),
        secs,
        eval_view: r.repair_sql.clone(),
    }
}
pub fn from_naive(r: &NaiveResult, secs: f64) -> ArmOut {
    ArmOut {
        cols: r
            .columns
            .iter()
            .map(|c| {
                let d = match c.decision {
                    NaiveDecision::Pass => "PASS",
                    NaiveDecision::Repair => "REPAIR",
                    NaiveDecision::Alert => "ALERT",
                };
                (c.column.clone(), d.to_string(), String::new())
            })
            .collect(),
        repair_sql: r.repair_sql.clone(),
        secs,
        eval_view: r.repair_sql.clone(),
    }
}

pub fn run_dcert_a(ep: &Episode, mode: Mode) -> Result<ArmOut> {
    let t0 = Instant::now();
    let mut o = AOptions::new(&ep.ref_p.display().to_string(), &ep.new_p.display().to_string(), KEY);
    o.mode = mode;
    let r = check_a(&o)?;
    Ok(from_dcert_a(&r, t0.elapsed().as_secs_f64()))
}
pub const NAIVE_ARMS: [(&str, f64); 2] = [("naive", crate::e1::NAIVE_TAU), ("naive_t01", crate::e1::NAIVE_TAU_SENS)];
pub fn run_naive(ep: &Episode) -> Result<Vec<(&'static str, ArmOut)>> {
    let t0 = Instant::now();
    let rs = naive_check_multi(&ep.ref_p.display().to_string(), &ep.new_p.display().to_string(), KEY, &NAIVE_ARMS.map(|a| a.1))?;
    let secs = t0.elapsed().as_secs_f64();
    Ok(NAIVE_ARMS.iter().zip(rs.iter()).map(|(a, r)| (a.0, from_naive(r, secs))).collect())
}
/// E1-dcert (envelope, coverage, uniqueness, replay; registered Q; calibration history from the pair that does not involve the holdout)
pub fn run_e1_dcert(ep: &Episode, qfile: &Path, hist: &Path) -> Result<ArmOut> {
    let t0 = Instant::now();
    let mut o = Options::new(&ep.ref_p.display().to_string(), &ep.new_p.display().to_string());
    o.key = Some(KEY.into());
    o.m_min = M_MIN;
    o.queries = Some(qfile.display().to_string());
    o.history = Some(hist.display().to_string());
    o.ablate = Ablate::default();
    let (v, view) = check_ex(&o)?;
    let cols = v
        .columns
        .iter()
        .map(|c| {
            let d = match c.decision {
                Decision::Pass => "PASS",
                Decision::Repair => "REPAIR",
                Decision::Quarantine => "QUARANTINE",
            };
            (c.column.clone(), d.to_string(), String::new())
        })
        .collect();
    Ok(ArmOut { cols, repair_sql: view.clone(), secs: t0.elapsed().as_secs_f64(), eval_view: view })
}

/// rows of each repaired column that differ from the truth column (exact DECIMAL(24,6) for numerics); a view that does not evaluate = all rows differ
pub fn column_mismatch(ep: &Episode, view_sql: &Option<String>, repaired: &[String]) -> Result<Vec<(String, i64)>> {
    let Some(sql) = view_sql else { return Ok(vec![]) };
    if repaired.is_empty() {
        return Ok(vec![]);
    }
    let db = Db::open_mem()?;
    if db.exec(sql).is_err() {
        return Ok(repaired.iter().map(|c| (c.clone(), ep.rows_new.max(1))).collect());
    }
    let tp = ep.truth_p.display().to_string().replace('\'', "''");
    let mut out = vec![];
    for c in repaired {
        let q = quote_ident(c);
        let kind = ep.cols.iter().find(|x| &x.0 == c).map(|x| x.1).unwrap_or(Kind::Text);
        let cmp = if kind == Kind::Num || kind == Kind::Int { format!("CAST(v.{q} AS DECIMAL(24,6)) IS DISTINCT FROM CAST(t.{q} AS DECIMAL(24,6))") } else { format!("v.{q} IS DISTINCT FROM t.{q}") };
        let k = quote_ident(KEY);
        let n = match db.scalar_i64(&format!("SELECT count(*) FROM batch__repaired v JOIN read_parquet('{tp}') t ON v.{k} = t.{k} WHERE {cmp}")) {
            Ok(n) => n + db.scalar_i64(&format!("SELECT count(*) FROM read_parquet('{tp}') t WHERE NOT EXISTS (SELECT 1 FROM batch__repaired v WHERE v.{k} = t.{k})")).unwrap_or(0),
            Err(_) => ep.rows_new.max(1),
        };
        out.push((c.clone(), n));
    }
    Ok(out)
}

/// judge one arm: record = per-arm JSON block read by the scorer
pub fn judge_arm(ep: &Episode, truth: &Truth, targets: &[String], out: &ArmOut) -> Result<Value> {
    let repaired = out.repaired();
    let mism = column_mismatch(ep, &out.eval_view, &repaired)?;
    let (qe, te) = judge(truth, &out.eval_view)?;
    let (wrong, why) = wrong_v2(targets, &repaired, &mism, qe);
    let dec = |c: &str| out.cols.iter().find(|x| x.0 == c).map(|x| (x.1.clone(), x.2.clone())).unwrap_or(("PASS".into(), String::new()));
    let tdec: Vec<Value> = targets.iter().map(|t| {
        let (d, c) = dec(t);
        json!({"c": t, "d": d, "class": c})
    }).collect();
    let all_targets_repaired = !targets.is_empty() && targets.iter().all(|t| repaired.contains(t));
    let covered = all_targets_repaired && !wrong && qe == Some(true) && te == Some(true);
    let untouched: Vec<Value> = out.cols.iter().filter(|c| c.0 != KEY && !targets.contains(&c.0) && c.1 != "PASS").map(|c| json!({"c": c.0, "d": c.1, "class": c.2})).collect();
    Ok(json!({
        "targets": tdec, "untouched_nonpass": untouched, "repaired": repaired, "mismatch": mism.iter().map(|m| json!([m.0, m.1])).collect::<Vec<_>>(),
        "q_equal": qe, "table_equal": te, "wrong": wrong, "why": why, "covered": covered, "secs": out.secs,
    }))
}

/// per-column rows for null episodes (no targets)
pub fn col_rows(out: &ArmOut) -> Vec<Value> {
    out.cols.iter().map(|c| json!({"c": c.0, "d": c.1, "class": c.2})).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }
    #[test]
    fn exact_repair_is_not_wrong() {
        let (w, _) = wrong_v2(&s(&["a"]), &s(&["a"]), &[("a".into(), 0)], Some(true));
        assert!(!w);
    }
    #[test]
    fn mismatching_column_is_wrong_even_if_queries_agree() {
        let (w, why) = wrong_v2(&s(&["a"]), &s(&["a"]), &[("a".into(), 3)], Some(true));
        assert!(w && why[0].contains("3 rows"));
    }
    #[test]
    fn query_difference_with_a_repair_is_wrong() {
        assert!(wrong_v2(&s(&["a"]), &s(&["a"]), &[("a".into(), 0)], Some(false)).0);
        // no repair at all: a differing query is the unrepaired delivery, not a wrong repair
        assert!(!wrong_v2(&s(&["a"]), &[], &[], None).0);
    }
    #[test]
    fn half_repaired_swap_is_wrong_even_when_the_repaired_half_is_exact() {
        // E1 post-mortem 1.5: energy_kj <- energy_kcal repaired and exact, energy_kcal quarantined
        let (w, why) = wrong_v2(&s(&["energy_kcal_100g", "energy_kj_100g"]), &s(&["energy_kj_100g"]), &[("energy_kj_100g".into(), 0)], Some(true));
        assert!(w && why.iter().any(|x| x.contains("half-repaired")));
        // both repaired exactly: fine
        assert!(!wrong_v2(&s(&["x", "y"]), &s(&["x", "y"]), &[("x".into(), 0), ("y".into(), 0)], Some(true)).0);
        // neither repaired: refusal, not wrong
        assert!(!wrong_v2(&s(&["x", "y"]), &[], &[], None).0);
    }
    #[test]
    fn repair_of_an_untouched_column_that_changes_it_is_wrong() {
        let (w, _) = wrong_v2(&s(&["a"]), &s(&["a", "b"]), &[("a".into(), 0), ("b".into(), 12)], Some(true));
        assert!(w);
    }
}
