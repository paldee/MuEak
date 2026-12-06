//! Naive explainer baseline (PRODUCT_PLAN 5.1.2): an Affidavit / Explain-Da-V-style best fit that is AUTO-APPLIED without the safety contract.
//! It reuses exactly the same closed-form candidate generators as `check` (so the only difference is the acceptance rule), and it:
//!   - ranks every candidate (rename, unit scale, sentinel, year offset, recode, and the diagnostic affine fits that `check` never repairs) by
//!     conflict rate on ALL witnesses, ties broken by simplicity then by column order;
//!   - applies the top-ranked candidate whenever its conflict rate is <= `tau` (fixed fit-error threshold);
//!   - has no natural-mutation envelope, no coverage clause, no uniqueness test, no mixed-regime check and no replay.
//! A column with no candidate under `tau` is an alert (the baseline's analogue of QUARANTINE).
use crate::fit::*;
use crate::replay::{view_sql, ColPlan};
use anyhow::Result;
use dc_core::*;
use dc_io::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NaiveDecision {
    /// top-ranked explanation is the identity
    Pass,
    /// top-ranked explanation is applied
    Repair,
    /// nothing fits within tau: alert
    Alert,
}
#[derive(Clone, Debug)]
pub struct NaiveColumn {
    pub column: String,
    pub decision: NaiveDecision,
    pub description: String,
    pub conflict_rate: f64,
    pub m: u64,
}
#[derive(Clone, Debug)]
pub struct NaiveResult {
    pub columns: Vec<NaiveColumn>,
    /// repair view over the new delivery (None when no column is repaired)
    pub repair_sql: Option<String>,
    pub key: Option<String>,
}

fn complexity(c: &Cand, ref_name: &str) -> u32 {
    let base = match &c.t.core {
        Core::Identity => 0,
        Core::Scale { .. } => 2,
        Core::YearOffset { .. } => 2,
        Core::Recode { .. } => 3,
        Core::Affine { .. } => 4,
    };
    base + if c.new_name != ref_name { 1 } else { 0 } + if c.t.null_to.is_some() { 1 } else { 0 }
}

/// `key` must be declared (the baseline does not discover keys). `tau`: maximum conflict rate on all witnesses.
pub fn naive_check(old: &str, new: &str, key: &str, tau: f64) -> Result<NaiveResult> {
    Ok(naive_check_multi(old, new, key, &[tau])?.remove(0))
}
/// Same baseline for several thresholds at the cost of one fit: the candidates and their conflict counts do not depend on `tau`.
pub fn naive_check_multi(old: &str, new: &str, key: &str, taus: &[f64]) -> Result<Vec<NaiveResult>> {
    let db = Db::open_mem()?;
    let (so, sn) = (Source::parse(old)?, Source::parse(new)?);
    db.load(REF, &so)?;
    db.load(NEW, &sn)?;
    let (rc, nc) = (db.columns(REF)?, db.columns(NEW)?);
    let w = db.fetch_witnesses(key, &rc, &nc)?;
    let mut cols: Vec<Vec<NaiveColumn>> = vec![vec![]; taus.len()];
    let mut plans: Vec<Vec<ColPlan>> = vec![vec![]; taus.len()];
    for (ai, a) in rc.iter().enumerate() {
        let same = nc.iter().find(|n| n.name == a.name).map(|n| (n.clone(), Transform::identity()));
        if a.name == key {
            for p in plans.iter_mut() {
                p.push(ColPlan { ref_col: a.clone(), src: same.clone() });
            }
            continue;
        }
        let x = &w.r[ai];
        let ref_domain = if a.kind.categorical() { db.domain(REF, &a.name, 64)? } else { None };
        let mut cands: Vec<Cand> = vec![];
        for (nj, b) in nc.iter().enumerate() {
            let y = &w.n[nj];
            if !kinds_compatible(a.kind, b.kind) {
                continue;
            }
            if a.kind.numeric() && b.kind.numeric() {
                cands.extend(numeric_cands(&x.num, &y.num, nj, &b.name));
            }
            if a.kind == Kind::Date {
                cands.extend(date_cands(&x.txt, &y.txt, nj, &b.name));
            }
            if a.kind.categorical() && b.kind.categorical() && (a.kind == Kind::Text || b.kind == Kind::Text || ref_domain.is_some()) {
                let new_domain = db.domain(NEW, &b.name, 64)?;
                let opts = CatOpts { allow_recode: ref_domain.is_some(), min_code_support: 1, ref_domain: ref_domain.clone(), new_domain };
                let mut cc = cat_cands(&x.txt, &y.txt, nj, &b.name, &opts);
                if a.kind.numeric() && b.kind.numeric() {
                    cc.retain(|c| !matches!(c.t.core, Core::Identity));
                }
                cands.extend(cc);
            }
        }
        let rate = |c: &Cand| if c.m_all == 0 { 1.0 } else { c.conf_all as f64 / c.m_all as f64 };
        for (ti, &tau) in taus.iter().enumerate() {
        let (cols, plans) = (&mut cols[ti], &mut plans[ti]);
        let best = cands
            .iter()
            .filter(|c| c.m_all > 0 && rate(c) <= tau)
            .min_by(|p, q| rate(p).partial_cmp(&rate(q)).unwrap().then(complexity(p, &a.name).cmp(&complexity(q, &a.name))).then(p.new_idx.cmp(&q.new_idx)));
        match best {
            Some(c) => {
                let ident = c.new_name == a.name && c.t.is_identity();
                cols.push(NaiveColumn {
                    column: a.name.clone(),
                    decision: if ident { NaiveDecision::Pass } else { NaiveDecision::Repair },
                    description: format!("{} <- {} via {}", a.name, c.new_name, c.t.describe()),
                    conflict_rate: rate(c),
                    m: c.m_all,
                });
                plans.push(ColPlan { ref_col: a.clone(), src: Some((nc[c.new_idx].clone(), c.t.clone())) });
            }
            None => {
                cols.push(NaiveColumn { column: a.name.clone(), decision: NaiveDecision::Alert, description: "no explanation within tau".into(), conflict_rate: 1.0, m: x.num.len() as u64 });
                plans.push(ColPlan { ref_col: a.clone(), src: same.clone() });
            }
        }
        }
    }
    let mut out = vec![];
    for (cols, plans) in cols.into_iter().zip(plans) {
        let any = cols.iter().any(|c| c.decision == NaiveDecision::Repair);
        let repair_sql = if any { Some(view_sql("batch__repaired", &plans, &nc, &sn.from_expr())) } else { None };
        out.push(NaiveResult { columns: cols, repair_sql, key: Some(key.to_string()) });
    }
    Ok(out)
}
