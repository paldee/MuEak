//! dcert-A (PLAN_A section 1): best-fit repair by default, REFUSE only on a closed list of named ambiguity classes, plus an audit report (see `audit.rs`).
//!
//! The candidate generators are the SAME closed-form fits as `check` / `naive` (`fit.rs`); the ranking rule (lowest conflict rate on all witnesses, then
//! simplicity, then column order) is copied from `naive.rs` (that file is hashed into the frozen E1 prereg, so it is not edited; a consistency test
//! `best_fit_agrees_with_naive` pins the two together). The only differences from the naive arm are the explicit detectors below. Every detector is a
//! pure function with its own unit test; `check_a` only wires them to data.
//!
//! Decision rule (fixed in text in PLAN_A section 1, constants in `Params`): REPAIR(h) iff h is in the vocabulary, its conflict rate is <= tau on all
//! witnesses and every rival h' that is not repair-equivalent on the whole new batch satisfies the distinguishing-set test: on the witnesses where
//! exactly one of h, h' reproduces the old value (the distinguishing rows D) |D| >= `min_d`, at least `agree` of D agrees with h and at most
//! `rival_max` of D agrees with h'.
use crate::fit::*;
use crate::replay::{view_sql, ColPlan};
use anyhow::Result;
use dc_core::*;
use dc_io::*;
use serde::{Deserialize, Serialize};

/// Constants of the rule. `Default` is the pre-registered configuration (tau is E1's naive value, 0.20 is the post-mortem margin, the others are new and
/// untested before the frozen run; none was tuned on data).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Params {
    pub tau: f64,
    pub min_d: u64,
    pub agree: f64,
    pub rival_max: f64,
    /// minimum informative (non-NULL old) witnesses for a non-identity repair
    pub min_informative: u64,
    /// recode: every old category needs this many witnesses
    pub recode_min_support: u64,
    /// mixed regime: |log10(median fresh / median witness)| above this on the repaired values
    pub mixed_log10: f64,
    pub mixed_min_rows: u64,
    /// a column is monotone (mixed-regime check skipped) when at least this share of its changed witnesses move up ...
    pub monotone_share: f64,
    /// ... and at least this many witnesses changed
    pub monotone_min_changed: u64,
    /// near-constant target: a recode onto a column whose most frequent value covers at least this share of the informative witnesses (hunt case ror_types_funder)
    pub near_constant_share: f64,
}
impl Default for Params {
    fn default() -> Self {
        Params { tau: 0.05, min_d: 30, agree: 0.80, rival_max: 0.20, min_informative: 30, recode_min_support: 10, mixed_log10: 0.5, mixed_min_rows: 100, monotone_share: 0.95, monotone_min_changed: 100, near_constant_share: 0.95 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
    AmbiguousScale,
    AmbiguousSwap,
    AmbiguousRecode,
    FewWitnesses,
    NonVocabularyFit,
    MixedRegime,
    PartialUnit,
    HeavyRevision,
    /// recode onto a near-constant column (found by the one-day hunt on real ROR releases, before the E2-A freeze)
    NearConstantTarget,
}
impl Refusal {
    pub const ALL: [Refusal; 9] = [Refusal::AmbiguousScale, Refusal::AmbiguousSwap, Refusal::AmbiguousRecode, Refusal::FewWitnesses, Refusal::NonVocabularyFit, Refusal::MixedRegime, Refusal::PartialUnit, Refusal::HeavyRevision, Refusal::NearConstantTarget];
    pub fn name(self) -> &'static str {
        match self {
            Refusal::AmbiguousScale => "AMBIGUOUS_SCALE",
            Refusal::AmbiguousSwap => "AMBIGUOUS_SWAP",
            Refusal::AmbiguousRecode => "AMBIGUOUS_RECODE",
            Refusal::FewWitnesses => "FEW_WITNESSES",
            Refusal::NonVocabularyFit => "NON_VOCABULARY_FIT",
            Refusal::MixedRegime => "MIXED_REGIME",
            Refusal::PartialUnit => "PARTIAL_UNIT",
            Refusal::HeavyRevision => "HEAVY_REVISION",
            Refusal::NearConstantTarget => "NEAR_CONSTANT_TARGET",
        }
    }
    /// what evidence would resolve the refusal (printed in the report)
    pub fn resolve_hint(self) -> &'static str {
        match self {
            Refusal::AmbiguousScale => "more witnesses with non-zero values, or a declared unit",
            Refusal::AmbiguousSwap => "more witnesses on which the two columns differ, or a declared column mapping",
            Refusal::AmbiguousRecode => "more witnesses per category, or a declared code map",
            Refusal::FewWitnesses => "a larger overlap window between the two deliveries",
            Refusal::NonVocabularyFit => "a declared definition change: the fit is a rate or tax, not a unit; it is diagnosed, never applied",
            Refusal::MixedRegime => "inspect the fresh rows: the fitted transform holds on re-delivered rows but not on new ones",
            Refusal::PartialUnit => "a swap or rename group is repaired as a whole or not at all; resolve the refused member",
            Refusal::NearConstantTarget => "the recode maps the column onto a (nearly) constant column: it would destroy the information in it; the real change is not explained",
            Refusal::HeavyRevision => "the best explanation leaves more than tau of the witnesses in conflict: see the audit section; nothing applied",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ADecision {
    Pass,
    Repair,
    Refuse,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AColumn {
    pub column: String,
    pub decision: ADecision,
    pub class: Option<Refusal>,
    pub description: String,
    pub conflict_rate: f64,
    pub m_witness: u64,
    pub informative: u64,
    /// new column the repaired value is read from (REPAIR only)
    pub src: Option<String>,
    pub rival: Option<String>,
    /// distinguishing rows against the nearest rival: (|D|, rows only h reproduces, rows only the rival reproduces)
    pub distinguishing: Option<(u64, u64, u64)>,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AResult {
    pub key: String,
    pub mode: String,
    pub params: Params,
    pub columns: Vec<AColumn>,
    pub repair_sql: Option<String>,
}
impl AResult {
    pub fn col(&self, n: &str) -> Option<&AColumn> {
        self.columns.iter().find(|c| c.column == n)
    }
    pub fn count(&self, d: ADecision) -> usize {
        self.columns.iter().filter(|c| c.decision == d).count()
    }
    /// 0 all PASS, 10 any REPAIR and no refusal, 20 any REFUSE
    pub fn exit_code(&self) -> i32 {
        if self.count(ADecision::Refuse) > 0 {
            20
        } else if self.count(ADecision::Repair) > 0 {
            10
        } else {
            0
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// dcert-A with every detector
    Full,
    /// the "naive + guards" arm of PLAN_A section 4: tau, m >= min_informative, vocabulary only, NO margin test, NO mixed-regime check, NO unit rule
    NaiveGuards,
}

#[derive(Clone, Debug)]
pub struct AOptions {
    pub old: String,
    pub new: String,
    pub key: String,
    pub params: Params,
    pub mode: Mode,
}
impl AOptions {
    pub fn new(old: &str, new: &str, key: &str) -> AOptions {
        AOptions { old: old.into(), new: new.into(), key: key.into(), params: Params::default(), mode: Mode::Full }
    }
}

// ------------------------------------------------------------------------------------------- ranking (same rule as naive.rs)
pub fn complexity(c: &Cand, ref_name: &str) -> u32 {
    let base = match &c.t.core {
        Core::Identity => 0,
        Core::Scale { .. } => 2,
        Core::YearOffset { .. } => 2,
        Core::Recode { .. } => 3,
        Core::Affine { .. } => 4,
    };
    base + if c.new_name != ref_name { 1 } else { 0 } + if c.t.null_to.is_some() { 1 } else { 0 }
}
pub fn rate(c: &Cand) -> f64 {
    if c.m_all == 0 {
        1.0
    } else {
        c.conf_all as f64 / c.m_all as f64
    }
}
/// index of the best candidate (lowest rate, then simplicity, then column order), regardless of tau
pub fn best_index(cands: &[Cand], ref_name: &str) -> Option<usize> {
    cands
        .iter()
        .enumerate()
        .filter(|(_, c)| c.m_all > 0)
        .min_by(|(_, p), (_, q)| rate(p).partial_cmp(&rate(q)).unwrap().then(complexity(p, ref_name).cmp(&complexity(q, ref_name))).then(p.new_idx.cmp(&q.new_idx)))
        .map(|(i, _)| i)
}

// ------------------------------------------------------------------------------------------- detectors (pure)
/// distinguishing rows of two hypotheses, from their conflict masks (true = conflict). A row distinguishes when exactly one of them reproduces the old value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dist {
    pub d: u64,
    pub h_only: u64,
    pub r_only: u64,
}
pub fn distinguishing(mh: &[bool], mr: &[bool]) -> Dist {
    let (mut h_only, mut r_only) = (0, 0);
    for (a, b) in mh.iter().zip(mr) {
        match (*a, *b) {
            (false, true) => h_only += 1,
            (true, false) => r_only += 1,
            _ => {}
        }
    }
    Dist { d: h_only + r_only, h_only, r_only }
}
/// the margin test of the decision rule
pub fn margin_ok(d: &Dist, p: &Params) -> bool {
    d.d >= p.min_d && d.h_only as f64 / d.d as f64 >= p.agree && d.r_only as f64 / d.d as f64 <= p.rival_max
}
/// class of the ambiguity between the chosen hypothesis `h` and a rival `r` that failed the margin test
pub fn ambiguity_class(h: &Cand, r: &Cand) -> Refusal {
    if !r.t.in_vocabulary() {
        Refusal::NonVocabularyFit
    } else if r.new_idx != h.new_idx {
        Refusal::AmbiguousSwap
    } else if matches!(h.t.core, Core::Recode { .. }) || matches!(r.t.core, Core::Recode { .. }) || h.t.null_to != r.t.null_to {
        Refusal::AmbiguousRecode
    } else {
        Refusal::AmbiguousScale
    }
}
/// `NON_VOCABULARY_FIT`: the best fit is an affine transform (a rate, a tax, gross -> net) outside the unit vocabulary
pub fn detect_non_vocabulary(best: &Cand) -> bool {
    matches!(best.t.core, Core::Affine { .. })
}
/// `AMBIGUOUS_RECODE` (own part): a recode with a category that has too few witnesses, unseen new codes, or a non-injective map
pub fn detect_recode_problem(best: &Cand) -> Option<String> {
    if let Core::Recode { .. } = &best.t.core {
        if let Some(r) = &best.incomplete {
            return Some(r.clone());
        }
        if !best.t.in_vocabulary() {
            return Some("the fitted map is not injective: not invertible".into());
        }
    }
    None
}
/// `FEW_WITNESSES`: a non-identity repair on fewer than `min_informative` informative witnesses
pub fn detect_few_witnesses(is_identity_same_name: bool, informative: u64, p: &Params) -> bool {
    !is_identity_same_name && informative < p.min_informative
}
/// `NEAR_CONSTANT_TARGET`: the chosen hypothesis is a recode whose target (the new column it reads) has one value covering `near_constant_share` of the
/// informative witnesses. `top` = count of the most frequent value, `n` = informative witnesses of the target.
pub fn detect_near_constant_target(is_recode: bool, top: u64, n: u64, p: &Params) -> bool {
    is_recode && n >= p.min_informative && top as f64 / n as f64 >= p.near_constant_share
}
/// (count of the most frequent non-NULL value, number of non-NULL values) of a witness column
pub fn top_share(c: &ColData) -> (u64, u64) {
    let mut h: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
    let mut n = 0u64;
    if !c.txt.is_empty() {
        for v in c.txt.iter().flatten() {
            *h.entry(v.clone()).or_default() += 1;
            n += 1;
        }
    } else {
        for v in c.num.iter().flatten() {
            *h.entry(v.to_string()).or_default() += 1;
            n += 1;
        }
    }
    (h.values().copied().max().unwrap_or(0), n)
}
/// `HEAVY_REVISION`: the best hypothesis (any) leaves more than tau of the witnesses in conflict
pub fn detect_heavy_revision(best_rate: f64, p: &Params) -> bool {
    best_rate > p.tau
}
/// `MIXED_REGIME` on the transform's residual: after applying the fitted repair, the typical magnitude of the fresh (not re-delivered) rows differs from
/// that of the witnesses by more than a factor 10^`mixed_log10`. Medians are of the non-zero absolute values.
pub fn detect_mixed_regime(med_witness: Option<f64>, n_witness: u64, med_fresh: Option<f64>, n_fresh: u64, p: &Params) -> bool {
    match (med_witness, med_fresh) {
        (Some(w), Some(f)) if n_witness >= p.mixed_min_rows && n_fresh >= p.mixed_min_rows && w > 0.0 && f > 0.0 => (f / w).log10().abs() > p.mixed_log10,
        _ => false,
    }
}
/// monotone column (counter, creation date): among the witnesses that changed at least `monotone_min_changed` moved and `monotone_share` of them upward.
/// The mixed-regime check is skipped for such columns (fresh rows are legitimately smaller / later; post-mortem K3).
pub fn is_monotone(x: &[Option<i128>], y: &[Option<i128>], p: &Params) -> bool {
    let (mut changed, mut up) = (0u64, 0u64);
    for (a, b) in x.iter().zip(y) {
        if let (Some(a), Some(b)) = (a, b) {
            if a != b {
                changed += 1;
                if b > a {
                    up += 1;
                }
            }
        }
    }
    changed >= p.monotone_min_changed && up as f64 / changed as f64 >= p.monotone_share
}
/// `PARTIAL_UNIT`: input per reference column; returns the indices of REPAIRed columns that must be demoted because their swap / rename group is only
/// partly repaired. A group = columns linked by "repaired from the new column that carries the name of another reference column".
pub struct UnitIn {
    pub col: String,
    /// new column the repair reads from (None unless repaired)
    pub src: Option<String>,
    pub repaired: bool,
}
pub fn partial_unit_violations(cols: &[UnitIn]) -> Vec<usize> {
    let n = cols.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut Vec<usize>, i: usize) -> usize {
        if p[i] != i {
            let r = find(p, p[i]);
            p[i] = r;
        }
        p[i]
    }
    let mut linked = vec![false; n];
    for i in 0..n {
        if let (true, Some(s)) = (cols[i].repaired, &cols[i].src) {
            if *s != cols[i].col {
                if let Some(j) = cols.iter().position(|c| c.col == *s) {
                    let (a, b) = (find(&mut parent, i), find(&mut parent, j));
                    parent[a] = b;
                    linked[i] = true;
                    linked[j] = true;
                }
            }
        }
    }
    let mut out = vec![];
    for i in 0..n {
        if !linked[i] {
            continue;
        }
        let root = find(&mut parent, i);
        let members: Vec<usize> = (0..n).filter(|&j| linked[j] && find(&mut parent, j) == root).collect();
        let whole = members.iter().all(|&j| cols[j].repaired && cols[j].src.as_deref() != Some(cols[j].col.as_str()));
        if !whole && cols[i].repaired {
            out.push(i);
        }
    }
    out
}

// ------------------------------------------------------------------------------------------- engine
/// All candidates for reference column `ai` (copy of the loop in `naive_check_multi`; `min_code_support` = recode support).
pub fn column_cands(db: &Db, w: &Witnesses, rc: &[ColInfo], nc: &[ColInfo], ai: usize, min_code_support: u64) -> Result<Vec<Cand>> {
    let a = &rc[ai];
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
            let opts = CatOpts { allow_recode: ref_domain.is_some(), min_code_support, ref_domain: ref_domain.clone(), new_domain };
            let mut cc = cat_cands(&x.txt, &y.txt, nj, &b.name, &opts);
            if a.kind.numeric() && b.kind.numeric() {
                cc.retain(|c| !matches!(c.t.core, Core::Identity));
            }
            cands.extend(cc);
        }
    }
    Ok(cands)
}

fn n_witness(c: &ColData) -> u64 {
    c.num.len().max(c.txt.len()) as u64
}
fn n_informative(c: &ColData) -> u64 {
    if !c.num.is_empty() {
        c.num.iter().filter(|v| v.is_some()).count() as u64
    } else {
        c.txt.iter().filter(|v| v.is_some()).count() as u64
    }
}

/// E2A-D2: the dcert-A copy of `Transform::inverse_expr` with TRY_CAST everywhere (a value that does not convert becomes NULL, i.e. a mismatch / unusable,
/// instead of a Conversion Error that aborts the whole job). `dc-core/transform.rs` (hashed by the frozen E1 prereg) is untouched; equal to the original
/// wherever every value converts.
pub(crate) fn inverse_expr_try(t: &Transform, new_col: &str, new_kind: Kind, ref_type: &str, ref_kind: Kind) -> Option<String> {
    if !t.in_vocabulary() {
        return None;
    }
    let lit = |v: &str, k: Kind| if k.numeric() { v.to_string() } else { quote_str(v) };
    let n = quote_ident(new_col);
    let base = match &t.core {
        Core::Identity => format!("TRY_CAST({n} AS {ref_type})"),
        Core::Scale { k } => {
            let p = if -*k >= 0 { format!("1{}", "0".repeat((-*k) as usize)) } else { format!("0.{}1", "0".repeat((*k - 1).unsigned_abs() as usize)) };
            format!("TRY_CAST(TRY_CAST({n} AS DECIMAL(24,6)) * {p} AS {ref_type})")
        }
        Core::YearOffset { k } => format!("TRY_CAST(TRY_CAST({n} AS DATE) - INTERVAL {k} YEAR AS {ref_type})"),
        Core::Recode { map } => {
            let whens: Vec<String> = map.iter().map(|(o, nw)| format!("WHEN {} THEN {}", lit(nw, new_kind), lit(o, ref_kind))).collect();
            format!("TRY_CAST(CASE {n} {} ELSE NULL END AS {ref_type})", whens.join(" "))
        }
        Core::Affine { .. } => return None,
    };
    Some(match &t.null_to {
        Some(s) => format!("CASE WHEN {n} = {} THEN NULL ELSE {base} END", lit(s, new_kind)),
        None => base,
    })
}

fn repair_expr(c: &Cand, a: &ColInfo, nc: &[ColInfo]) -> Option<String> {
    let n = &nc[c.new_idx];
    inverse_expr_try(&c.t, &n.name, n.kind, &a.db_type, a.kind)
}

/// number of rows of the whole new batch on which the two hypotheses produce a different repaired value (None: one of them cannot be repaired)
fn batch_difference(db: &Db, h: &Cand, r: &Cand, a: &ColInfo, nc: &[ColInfo]) -> Result<Option<i64>> {
    let (Some(e1), Some(e2)) = (repair_expr(h, a, nc), repair_expr(r, a, nc)) else { return Ok(None) };
    Ok(Some(db.scalar_i64(&format!("SELECT count(*) FROM {NEW} WHERE ({e1}) IS DISTINCT FROM ({e2})"))?))
}

fn describe(c: &Cand, a: &ColInfo) -> String {
    format!("{} <- {} via {}", a.name, c.new_name, c.t.describe())
}

fn median_stats(db: &Db, expr: &str) -> Result<(Option<f64>, u64, Option<f64>, u64)> {
    let r = db.rows_str(
        &format!(
            "SELECT CAST(quantile_cont(abs(v), 0.5) FILTER (WHERE _fresh AND v IS NOT NULL AND v <> 0) AS VARCHAR), CAST(count(*) FILTER (WHERE _fresh AND v IS NOT NULL AND v <> 0) AS VARCHAR), \
             CAST(quantile_cont(abs(v), 0.5) FILTER (WHERE NOT _fresh AND v IS NOT NULL AND v <> 0) AS VARCHAR), CAST(count(*) FILTER (WHERE NOT _fresh AND v IS NOT NULL AND v <> 0) AS VARCHAR) \
             FROM (SELECT TRY_CAST(({expr}) AS DOUBLE) AS v, _fresh FROM new_x)"
        ),
        4,
    )?;
    let f = |s: &Option<String>| s.as_ref().and_then(|x| x.parse::<f64>().ok());
    let u = |s: &Option<String>| s.as_ref().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0) as u64;
    Ok((f(&r[0][0]), u(&r[0][1]), f(&r[0][2]), u(&r[0][3])))
}

/// dcert-A on one pair of deliveries.
pub fn check_a(o: &AOptions) -> Result<AResult> {
    let p = &o.params;
    let db = Db::open_mem()?;
    let (so, sn) = (Source::parse(&o.old)?, Source::parse(&o.new)?);
    db.load(REF, &so)?;
    db.load(NEW, &sn)?;
    let (rc, nc) = (db.columns(REF)?, db.columns(NEW)?);
    let w = db.fetch_witnesses(&o.key, &rc, &nc)?;
    let kq = quote_ident(&o.key);
    let mut have_new_x = false;
    let mut ensure_new_x = |db: &Db| -> Result<()> {
        if !have_new_x {
            db.exec(&format!(
                "CREATE OR REPLACE TABLE new_x AS SELECT n.*, (r.k IS NULL) AS _fresh FROM {NEW} n LEFT JOIN (SELECT DISTINCT CAST({kq} AS VARCHAR) AS k FROM {REF}) r ON CAST(n.{kq} AS VARCHAR) = r.k"
            ))?;
            have_new_x = true;
        }
        Ok(())
    };
    let guards_only = o.mode == Mode::NaiveGuards;
    let support = if guards_only { 1 } else { p.recode_min_support };
    let mut cols: Vec<AColumn> = vec![];
    let mut chosen: Vec<Option<Cand>> = vec![]; // the hypothesis behind every column (None: key / no hypothesis)
    for (ai, a) in rc.iter().enumerate() {
        let x = &w.r[ai];
        let (mw, inf) = (n_witness(x), n_informative(x));
        let mk = |decision, class: Option<Refusal>, description: String, rate: f64, src: Option<String>, note: String| AColumn {
            column: a.name.clone(),
            decision,
            class,
            description,
            conflict_rate: rate,
            m_witness: mw,
            informative: inf,
            src,
            rival: None,
            distinguishing: None,
            note,
        };
        if a.name == o.key {
            cols.push(mk(ADecision::Pass, None, "key".into(), 0.0, Some(a.name.clone()), String::new()));
            chosen.push(None);
            continue;
        }
        let cands = column_cands(&db, &w, &rc, &nc, ai, support)?;
        let Some(bi) = best_index(&cands, &a.name) else {
            cols.push(mk(ADecision::Refuse, Some(Refusal::FewWitnesses), "no candidate with witnesses".into(), 1.0, None, "no witness rows or no compatible new column".into()));
            chosen.push(None);
            continue;
        };
        let best = &cands[bi];
        let r_best = rate(best);
        let desc = describe(best, a);
        let refuse = |c: Refusal, note: String, rival: Option<String>, dist: Option<(u64, u64, u64)>| {
            let mut col = mk(ADecision::Refuse, Some(c), desc.clone(), r_best, None, note);
            col.rival = rival;
            col.distinguishing = dist;
            col
        };
        // 1. heavy revision: the best explanation is still above tau
        if detect_heavy_revision(r_best, p) {
            cols.push(refuse(Refusal::HeavyRevision, format!("best explanation leaves {:.2}% of {} witnesses in conflict (tau {:.2}%)", 100.0 * r_best, best.m_all, 100.0 * p.tau), None, None));
            chosen.push(Some(best.clone()));
            continue;
        }
        let is_identity_same = best.t.is_identity() && best.new_name == a.name;
        // 2. NAIVE-GUARDS arm: vocabulary + witness count only
        if guards_only {
            let col = if !best.t.in_vocabulary() || (!is_identity_same && inf < p.min_informative) || best.incomplete.is_some() {
                let c = if !best.t.in_vocabulary() { Refusal::NonVocabularyFit } else { Refusal::FewWitnesses };
                refuse(c, "guard: out of vocabulary, too few witnesses or incomplete recode".into(), None, None)
            } else if is_identity_same {
                mk(ADecision::Pass, None, desc.clone(), r_best, Some(a.name.clone()), String::new())
            } else {
                mk(ADecision::Repair, None, desc.clone(), r_best, Some(best.new_name.clone()), String::new())
            };
            chosen.push(Some(best.clone()));
            cols.push(col);
            continue;
        }
        // 3. non-vocabulary fit
        if detect_non_vocabulary(best) {
            cols.push(refuse(Refusal::NonVocabularyFit, "best fit is an affine transform outside the unit vocabulary: diagnosed, not applied".into(), None, None));
            chosen.push(Some(best.clone()));
            continue;
        }
        // 3b. near-constant target of a recode (hunt case)
        {
            let (top, nn) = top_share(&w.n[best.new_idx]);
            if detect_near_constant_target(matches!(best.t.core, Core::Recode { .. }), top, nn, p) {
                cols.push(refuse(Refusal::NearConstantTarget, format!("recode onto column '{}' whose most frequent value covers {:.2}% of {nn} informative witnesses", best.new_name, 100.0 * top as f64 / nn as f64), None, None));
                chosen.push(Some(best.clone()));
                continue;
            }
        }
        // 4. recode problems of the chosen map
        if let Some(why) = detect_recode_problem(best) {
            cols.push(refuse(Refusal::AmbiguousRecode, why, None, None));
            chosen.push(Some(best.clone()));
            continue;
        }
        // 5. too few witnesses for a non-identity repair
        if detect_few_witnesses(is_identity_same, inf, p) {
            cols.push(refuse(Refusal::FewWitnesses, format!("only {inf} informative witnesses (< {})", p.min_informative), None, None));
            chosen.push(Some(best.clone()));
            continue;
        }
        // 6. rivals: distinguishing-set test against every other hypothesis; failing rivals are excused only when repair-equivalent on the whole new batch
        let mut verdict: Option<AColumn> = None;
        let mut nearest: Option<(Dist, String)> = None;
        for (ri, r) in cands.iter().enumerate() {
            if ri == bi || r.m_all == 0 {
                continue;
            }
            let dist = distinguishing(&best.mask, &r.mask);
            if nearest.as_ref().map(|(n, _)| dist.d < n.d || (dist.d == n.d && dist.h_only < n.h_only)).unwrap_or(true) && !margin_ok(&dist, p) {
                nearest = Some((dist, describe(r, a)));
            }
            if margin_ok(&dist, p) {
                continue;
            }
            ensure_new_x(&db)?;
            match batch_difference(&db, best, r, a, &nc)? {
                Some(0) => continue,
                _ => {
                    let c = ambiguity_class(best, r);
                    let note = format!("rival '{}' is not separated: |D|={} (min {}), h agrees on {}, rival on {}", describe(r, a), dist.d, p.min_d, dist.h_only, dist.r_only);
                    verdict = Some(refuse(c, note, Some(describe(r, a)), Some((dist.d, dist.h_only, dist.r_only))));
                    break;
                }
            }
        }
        if let Some(v) = verdict {
            cols.push(v);
            chosen.push(Some(best.clone()));
            continue;
        }
        // 7. mixed regime on the repaired values (numeric columns, non-monotone)
        if a.kind.numeric() && a.kind != Kind::Date {
            let nj = best.new_idx;
            let monotone = best.t.is_identity() && is_monotone(&x.num, &w.n[nj].num, p);
            if !monotone {
                if let Some(e) = repair_expr(best, a, &nc) {
                    ensure_new_x(&db)?;
                    let (mf, nf, mwit, nw) = median_stats(&db, &e)?;
                    if detect_mixed_regime(mwit, nw, mf, nf, p) {
                        cols.push(refuse(
                            Refusal::MixedRegime,
                            format!("after the fitted repair the fresh rows (median |v| {:.4}, n={nf}) differ from the re-delivered rows (median {:.4}, n={nw}) by more than 10^{}", mf.unwrap_or(0.0), mwit.unwrap_or(0.0), p.mixed_log10),
                            None,
                            None,
                        ));
                        chosen.push(Some(best.clone()));
                        continue;
                    }
                }
            }
        }
        let mut c = if is_identity_same {
            mk(ADecision::Pass, None, desc.clone(), r_best, Some(a.name.clone()), String::new())
        } else {
            mk(ADecision::Repair, None, desc.clone(), r_best, Some(best.new_name.clone()), String::new())
        };
        if let Some((d, rv)) = nearest {
            c.rival = Some(rv);
            c.distinguishing = Some((d.d, d.h_only, d.r_only));
        }
        cols.push(c);
        chosen.push(Some(best.clone()));
    }
    // 8. unit rule (swap / rename groups are repaired whole or not at all)
    if !guards_only {
        let ins: Vec<UnitIn> = cols.iter().map(|c| UnitIn { col: c.column.clone(), src: c.src.clone(), repaired: c.decision == ADecision::Repair }).collect();
        for i in partial_unit_violations(&ins) {
            let c = &mut cols[i];
            c.decision = ADecision::Refuse;
            c.class = Some(Refusal::PartialUnit);
            c.note = format!("part of a swap / rename group that is not repaired as a whole (was: {})", c.description);
            c.src = None;
        }
    }
    // repair view
    let mut plans: Vec<ColPlan> = vec![];
    for (ai, a) in rc.iter().enumerate() {
        let same = nc.iter().find(|n| n.name == a.name).map(|n| (n.clone(), Transform::identity()));
        match (&cols[ai].decision, &chosen[ai]) {
            (ADecision::Repair, Some(c)) => plans.push(ColPlan { ref_col: a.clone(), src: Some((nc[c.new_idx].clone(), c.t.clone())) }),
            _ => plans.push(ColPlan { ref_col: a.clone(), src: same }),
        }
    }
    let any = cols.iter().any(|c| c.decision == ADecision::Repair);
    let repair_sql = if any { Some(view_sql("batch__repaired", &plans, &nc, &sn.from_expr())) } else { None };
    Ok(AResult { key: o.key.clone(), mode: if guards_only { "naive_guards".into() } else { "dcert_a".into() }, params: p.clone(), columns: cols, repair_sql })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(t: Transform, idx: usize, mask: Vec<bool>) -> Cand {
        let (m_all, conf_all, m_held, conf_held) = count_masks(&mask);
        Cand { new_idx: idx, new_name: format!("c{idx}"), t, m_all, conf_all, m_held, conf_held, mask, incomplete: None }
    }
    fn scale(k: i32) -> Transform {
        Transform { core: Core::Scale { k }, null_to: None }
    }

    #[test]
    fn distinguishing_counts_rows_where_exactly_one_is_right() {
        let h = [false, false, true, true, false];
        let r = [true, false, true, false, false];
        let d = distinguishing(&h, &r);
        assert_eq!((d.d, d.h_only, d.r_only), (2, 1, 1));
    }
    #[test]
    fn margin_rule_thresholds() {
        let p = Params::default();
        assert!(margin_ok(&Dist { d: 30, h_only: 30, r_only: 0 }, &p));
        assert!(!margin_ok(&Dist { d: 29, h_only: 29, r_only: 0 }, &p), "fewer than min_d distinguishing rows");
        assert!(margin_ok(&Dist { d: 100, h_only: 80, r_only: 20 }, &p), "exactly at the margin passes");
        assert!(!margin_ok(&Dist { d: 100, h_only: 79, r_only: 21 }, &p));
        assert!(!margin_ok(&Dist { d: 0, h_only: 0, r_only: 0 }, &p));
    }
    #[test]
    fn ambiguity_classes() {
        let m = vec![false; 4];
        let h = cand(scale(3), 0, m.clone());
        assert_eq!(ambiguity_class(&h, &cand(scale(2), 0, m.clone())), Refusal::AmbiguousScale);
        assert_eq!(ambiguity_class(&h, &cand(Transform::identity(), 0, m.clone())), Refusal::AmbiguousScale);
        assert_eq!(ambiguity_class(&h, &cand(scale(3), 1, m.clone())), Refusal::AmbiguousSwap);
        let rec = Transform { core: Core::Recode { map: vec![("a".into(), "b".into())] }, null_to: None };
        assert_eq!(ambiguity_class(&cand(rec.clone(), 0, m.clone()), &cand(Transform::identity(), 0, m.clone())), Refusal::AmbiguousRecode);
        let sent = Transform { core: Core::Identity, null_to: Some("-1".into()) };
        assert_eq!(ambiguity_class(&cand(Transform::identity(), 0, m.clone()), &cand(sent, 0, m.clone())), Refusal::AmbiguousRecode);
        let aff = Transform { core: Core::Affine { num: 93, den: 100, offset_micro: 0 }, null_to: None };
        assert_eq!(ambiguity_class(&h, &cand(aff, 0, m)), Refusal::NonVocabularyFit);
    }
    #[test]
    fn non_vocabulary_detector() {
        let aff = Transform { core: Core::Affine { num: 93, den: 100, offset_micro: 0 }, null_to: None };
        assert!(detect_non_vocabulary(&cand(aff, 0, vec![false])));
        assert!(!detect_non_vocabulary(&cand(scale(3), 0, vec![false])));
        assert!(!detect_non_vocabulary(&cand(Transform::identity(), 0, vec![false])));
    }
    #[test]
    fn recode_detector() {
        let ok = Transform { core: Core::Recode { map: vec![("a".into(), "ga".into()), ("b".into(), "gb".into())] }, null_to: None };
        let c = cand(ok, 0, vec![false]);
        assert!(detect_recode_problem(&c).is_none());
        let mut c2 = c.clone();
        c2.incomplete = Some("old codes without enough witnesses".into());
        assert!(detect_recode_problem(&c2).is_some());
        let noninj = Transform { core: Core::Recode { map: vec![("a".into(), "x".into()), ("b".into(), "x".into())] }, null_to: None };
        assert!(detect_recode_problem(&cand(noninj, 0, vec![false])).is_some(), "non-injective map");
    }
    #[test]
    fn near_constant_target_detector() {
        let p = Params::default();
        assert!(detect_near_constant_target(true, 9988, 10000, &p), "the ROR case: 99.88%");
        assert!(!detect_near_constant_target(true, 9400, 10000, &p));
        assert!(detect_near_constant_target(true, 95, 100, &p), "exactly at the share");
        assert!(!detect_near_constant_target(false, 9988, 10000, &p), "only recodes are checked");
        assert!(!detect_near_constant_target(true, 29, 29, &p), "too few informative witnesses: left to FEW_WITNESSES");
        let c = ColData { name: "x".into(), kind: Some(Kind::Text), num: vec![], txt: vec![Some("a".into()), Some("a".into()), Some("b".into()), None] };
        assert_eq!(top_share(&c), (2, 3));
    }
    #[test]
    fn few_witnesses_detector() {
        let p = Params::default();
        assert!(detect_few_witnesses(false, 29, &p));
        assert!(!detect_few_witnesses(false, 30, &p));
        assert!(!detect_few_witnesses(true, 3, &p), "identity needs no witnesses");
    }
    #[test]
    fn heavy_revision_detector() {
        let p = Params::default();
        assert!(!detect_heavy_revision(0.05, &p));
        assert!(detect_heavy_revision(0.0501, &p));
    }
    #[test]
    fn mixed_regime_detector() {
        let p = Params::default();
        assert!(detect_mixed_regime(Some(10.0), 500, Some(1000.0), 200, &p), "factor 100");
        assert!(!detect_mixed_regime(Some(10.0), 500, Some(20.0), 200, &p), "factor 2 is natural");
        assert!(!detect_mixed_regime(Some(10.0), 500, Some(1000.0), 50, &p), "too few fresh rows: not evaluated");
        assert!(!detect_mixed_regime(None, 500, Some(1000.0), 200, &p));
        assert!(detect_mixed_regime(Some(1000.0), 500, Some(10.0), 200, &p), "symmetric");
    }
    #[test]
    fn monotone_detector() {
        let p = Params::default();
        let x: Vec<Option<i128>> = (0..300).map(|i| Some(i)).collect();
        let up: Vec<Option<i128>> = (0..300).map(|i| Some(i + 5)).collect();
        assert!(is_monotone(&x, &up, &p));
        let mixed: Vec<Option<i128>> = (0..300).map(|i| Some(if i % 2 == 0 { i + 5 } else { i - 5 })).collect();
        assert!(!is_monotone(&x, &mixed, &p));
        assert!(!is_monotone(&x, &x, &p), "no changed rows: not monotone");
        let few: Vec<Option<i128>> = (0..300).map(|i| Some(if i < 10 { i + 5 } else { i })).collect();
        assert!(!is_monotone(&x, &few, &p), "fewer than 100 changed rows");
    }
    fn u(c: &str, src: Option<&str>, rep: bool) -> UnitIn {
        UnitIn { col: c.into(), src: src.map(String::from), repaired: rep }
    }
    #[test]
    fn partial_unit_rule() {
        // complete swap: both repaired from each other
        assert!(partial_unit_violations(&[u("a", Some("b"), true), u("b", Some("a"), true), u("c", Some("c"), false)]).is_empty());
        // half swap: a repaired from b, b refused
        assert_eq!(partial_unit_violations(&[u("a", Some("b"), true), u("b", None, false)]), vec![0]);
        // a repaired from b but b passes as identity
        assert_eq!(partial_unit_violations(&[u("a", Some("b"), true), u("b", Some("b"), false)]), vec![0]);
        // plain rename to a name that is not a reference column: no unit
        assert!(partial_unit_violations(&[u("a", Some("a__v2"), true), u("b", Some("b"), false)]).is_empty());
        // 3-cycle with one member refused: both repaired members demoted
        let v = partial_unit_violations(&[u("a", Some("b"), true), u("b", Some("c"), true), u("c", None, false)]);
        assert_eq!(v, vec![0, 1]);
        // 3-cycle whole
        assert!(partial_unit_violations(&[u("a", Some("b"), true), u("b", Some("c"), true), u("c", Some("a"), true)]).is_empty());
    }
    // ---- E2A-D2: type-incompatible candidate pairs must count as mismatches, never as errors ----
    fn colinfo(name: &str, ty: &str) -> ColInfo {
        ColInfo { name: name.into(), db_type: ty.into(), kind: Kind::from_duckdb(ty) }
    }
    fn diff_count(db: &Db, a: &ColInfo, nc: &[ColInfo], ni: usize, nj: usize, t: Transform) -> i64 {
        let h = cand(t.clone(), ni, vec![]);
        let r = cand(t, nj, vec![]);
        batch_difference(db, &h, &r, a, nc).unwrap().unwrap()
    }
    #[test]
    fn string_barcode_vs_integer_column_is_not_an_error() {
        let db = Db::open_mem().unwrap();
        db.exec("CREATE TABLE new_t AS SELECT * FROM (VALUES ('0072940146100', 1), ('12', 2), (NULL, 3), ('77', 77)) v(code, nova_group)").unwrap();
        let nc = vec![colinfo("code", "VARCHAR"), colinfo("nova_group", "INTEGER")];
        let a = colinfo("a", "INTEGER");
        // '0072940146100' does not fit INT32 -> NULL: it differs from nova_group=1; '12' vs 2 differs; NULL vs 3 differs; '77' vs 77 equal
        assert_eq!(diff_count(&db, &a, &nc, 0, 1, Transform::identity()), 3);
    }
    #[test]
    fn unknown_sentinel_grades_are_mismatches_not_errors() {
        let db = Db::open_mem().unwrap();
        db.exec("CREATE TABLE new_t AS SELECT * FROM (VALUES ('c', 1), ('unknown', 2), ('a', 3), ('4', 4)) v(nutriscore_grade, nutriscore_score)").unwrap();
        let nc = vec![colinfo("nutriscore_grade", "VARCHAR"), colinfo("nutriscore_score", "BIGINT")];
        let a = colinfo("a", "BIGINT");
        let t = Transform { core: Core::Identity, null_to: Some("unknown".into()) };
        // c -> NULL vs 1 (differ); unknown -> NULL vs 2 (differ); a -> NULL vs 3 (differ); '4' -> 4 vs 4 (equal)
        let e1 = repair_expr(&cand(t.clone(), 0, vec![]), &a, &nc).unwrap();
        assert!(e1.contains("TRY_CAST") && !e1.replace("TRY_CAST", "").contains("CAST("));
        let sql = format!("SELECT count(*) FROM {NEW} WHERE ({e1}) IS DISTINCT FROM (TRY_CAST(nutriscore_score AS BIGINT))");
        assert_eq!(db.scalar_i64(&sql).unwrap(), 3);
    }
    #[test]
    fn mixed_types_agree_with_plain_cast_when_everything_converts() {
        let db = Db::open_mem().unwrap();
        db.exec("CREATE TABLE new_t AS SELECT * FROM (VALUES ('5', 5), ('7', 7), ('9', 10)) v(s, i)").unwrap();
        let nc = vec![colinfo("s", "VARCHAR"), colinfo("i", "INTEGER")];
        let a = colinfo("a", "INTEGER");
        let t = Transform { core: Core::Scale { k: -1 }, null_to: None };
        let tc = inverse_expr_try(&t, "s", Kind::from_duckdb("VARCHAR"), "INTEGER", a.kind).unwrap();
        let orig = t.inverse_expr("s", Kind::from_duckdb("VARCHAR"), "INTEGER", a.kind).unwrap();
        let (x, y) = (format!("SELECT count(*) FROM new_t WHERE ({tc}) IS DISTINCT FROM ({orig})"), diff_count(&db, &a, &nc, 0, 1, t));
        assert_eq!(db.scalar_i64(&x).unwrap(), 0, "TRY_CAST equals CAST wherever every value converts");
        assert_eq!(y, 1);
        assert_eq!(orig.replace("CAST(", "TRY_CAST(").replace("TRY_TRY_", "TRY_"), tc, "same expression modulo TRY_");
    }

}
