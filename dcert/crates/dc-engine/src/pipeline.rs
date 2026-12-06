use crate::fit::*;
use crate::replay::{replay, view_sql, ColPlan};
use crate::stats::{allowed_conflicts, cp_upper};
use anyhow::{Context, Result};
use dc_core::*;
use dc_io::*;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Options {
    pub old: String,
    pub new: String,
    pub key: Option<String>,
    pub queries: Option<String>,
    pub qtable: String,
    pub m_min: u64,
    pub min_code_support: u64,
    pub rho_default: f64,
    pub history: Option<String>,
    pub ablate: Ablate,
}
/// Ablation switches (E1, PRODUCT_PLAN 5.1.3). All false = the full contract.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ablate {
    /// ignore history / flat rho+: rho+ = 0 (no natural-mutation tolerance)
    pub no_envelope: bool,
    /// skip the coverage clauses (m_min, support, sentinel legitimacy, incomplete recode)
    pub no_coverage: bool,
    /// skip uniqueness: no exclusive-matching test, an ambiguous set resolves to its first member
    pub no_uniqueness: bool,
    /// skip clause (v): a failing replay no longer quarantines the repair
    pub no_replay: bool,
}
impl Options {
    pub fn new(old: &str, new: &str) -> Options {
        Options { old: old.into(), new: new.into(), key: None, queries: None, qtable: "batch".into(), m_min: 100, min_code_support: 3, rho_default: 0.0, history: None, ablate: Ablate::default() }
    }
}

fn split_statements(text: &str) -> Vec<String> {
    let mut out = vec![];
    let (mut cur, mut inq) = (String::new(), false);
    for ch in text.chars() {
        if ch == '\'' {
            inq = !inq;
        }
        if ch == ';' && !inq {
            if !cur.trim().is_empty() {
                out.push(cur.trim().to_string());
            }
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// Over-approximate: does any registered query mention the column name (or select *)?
fn reads_column(qtext_lower: &str, col: &str) -> bool {
    let norm: String = qtext_lower.split_whitespace().collect::<Vec<_>>().join(" ");
    if norm.contains("select *") || norm.contains(".*") || norm.contains(", *") {
        return true;
    }
    let c = col.to_ascii_lowercase();
    let b = qtext_lower.as_bytes();
    let mut start = 0;
    while let Some(p) = qtext_lower[start..].find(&c) {
        let i = start + p;
        let before = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
        let j = i + c.len();
        let after = j >= b.len() || !(b[j].is_ascii_alphanumeric() || b[j] == b'_');
        if before && after {
            return true;
        }
        start = i + 1;
    }
    false
}

/// per-column pooled (conflicts, rows) of identity over history pairs -> Clopper-Pearson upper bound
pub fn load_history(path: &str) -> Result<HashMap<String, f64>> {
    let text = std::fs::read_to_string(path).with_context(|| format!("read history {path}"))?;
    let v: serde_json::Value = serde_json::from_str(&text)?;
    // precomputed form: {"rho_plus": {"column": upper_bound, ...}} (written by `dcert e1` once per calibration pair)
    if let Some(m) = v.get("rho_plus").and_then(|x| x.as_object()) {
        return Ok(m.iter().filter_map(|(k, x)| x.as_f64().map(|f| (k.clone(), f))).collect());
    }
    let base = std::path::Path::new(path).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let mut pooled: HashMap<String, (u64, u64)> = HashMap::new();
    for p in v.as_array().context("history must be a JSON array of {old,new,key}")? {
        let get = |k: &str| -> Result<String> { Ok(p[k].as_str().with_context(|| format!("history entry missing '{k}'"))?.to_string()) };
        let res = |s: String| -> String { if std::path::Path::new(&s).is_absolute() { s } else { base.join(&s).display().to_string() } };
        let (old, new, key) = (res(get("old")?), res(get("new")?), get("key")?);
        let db = Db::open_mem()?;
        db.load(REF, &Source::parse(&old)?)?;
        db.load(NEW, &Source::parse(&new)?)?;
        let (rc, nc) = (db.columns(REF)?, db.columns(NEW)?);
        let w = db.fetch_witnesses(&key, &rc, &nc)?;
        for (i, c) in rc.iter().enumerate() {
            if let Some(j) = nc.iter().position(|n| n.name == c.name) {
                let mask = identity_mask(&w.r[i], &w.n[j]);
                let e = pooled.entry(c.name.clone()).or_default();
                e.0 += mask.iter().filter(|b| **b).count() as u64;
                e.1 += mask.len() as u64;
            }
        }
    }
    Ok(pooled.into_iter().map(|(k, (c, m))| (k, cp_upper(c, m, 0.05))).collect())
}

fn hdesc(ref_col: &str, c: &Cand, repairable: bool, note: Option<String>) -> HypothesisDesc {
    HypothesisDesc {
        ref_column: ref_col.to_string(),
        new_column: Some(c.new_name.clone()),
        transform: c.t.clone(),
        description: format!("{ref_col} <- {} via {}", c.new_name, c.t.describe()),
        m_rows: c.m_all,
        conflicts: c.conf_all,
        explained_fraction: if c.m_all == 0 { 0.0 } else { 1.0 - c.conf_all as f64 / c.m_all as f64 },
        repairable,
        note,
    }
}

#[derive(Clone)]
enum Outcome {
    /// identity consistent
    Pass(Cand),
    Repair(Cand),
    Ambiguous(Vec<Cand>),
    Fail { reason: String, surviving: Vec<HypothesisDesc>, clauses: Clauses, dropped: bool },
    Digest,
}

fn mixed_regime(db: &Db, key: &str, rcol: &ColInfo, ncol: &ColInfo, m_min: u64) -> Result<Option<String>> {
    if rcol.name == key {
        return Ok(None);
    }
    let c = quote_ident(&ncol.name);
    let k = quote_ident(key);
    let w_in = format!("CAST({k} AS VARCHAR) IN (SELECT CAST({k} AS VARCHAR) FROM {REF})");
    let cnt = |cond: &str| db.scalar_i64(&format!("SELECT count({c}) FROM {NEW} WHERE {cond}"));
    let (nw_cond, w_cond) = (format!("NOT ({w_in})"), w_in.clone());
    if (cnt(&nw_cond)? as u64) < m_min || (cnt(&w_cond)? as u64) < m_min {
        return Ok(None);
    }
    let med = |expr: &str, cond: &str| -> Result<Option<f64>> {
        Ok(db.scalar_str(&format!("SELECT CAST(median({expr}) AS VARCHAR) FROM {NEW} WHERE {cond}"))?.and_then(|s| s.parse().ok()))
    };
    if ncol.kind.numeric() {
        let e = format!("CAST({c} AS DOUBLE)");
        if let (Some(mw), Some(mn)) = (med(&e, &w_cond)?, med(&e, &nw_cond)?) {
            if mw != 0.0 {
                let r = mn / mw;
                if !(1.0 / 3.0..=3.0).contains(&r) {
                    return Ok(Some(format!("mixed regime: median of '{}' in non-witness rows is {:.4}x the median in re-delivered rows (witness {mw}, non-witness {mn})", ncol.name, r)));
                }
            }
        }
    } else if ncol.kind == Kind::Date {
        let e = format!("year(CAST({c} AS DATE))");
        if let (Some(mw), Some(mn)) = (med(&e, &w_cond)?, med(&e, &nw_cond)?) {
            if (mw - mn).abs() >= 2.0 {
                return Ok(Some(format!("mixed regime: median year of '{}' differs between non-witness ({mn}) and re-delivered rows ({mw})", ncol.name)));
            }
        }
    }
    if ncol.kind.categorical() {
        if let Some(dom) = db.domain(NEW, &ncol.name, 64)? {
            let _ = dom;
            let frac = db.scalar_str(&format!(
                "SELECT CAST(avg(CASE WHEN {c} IN (SELECT DISTINCT {c} FROM {NEW} WHERE {w_cond} AND {c} IS NOT NULL) THEN 0.0 ELSE 1.0 END) AS VARCHAR) FROM {NEW} WHERE {nw_cond} AND {c} IS NOT NULL"
            ))?;
            if let Some(f) = frac.and_then(|s| s.parse::<f64>().ok()) {
                if f > 0.05 {
                    return Ok(Some(format!("mixed regime: {:.1}% of non-witness values of '{}' are outside the domain seen in re-delivered rows", f * 100.0, ncol.name)));
                }
            }
        }
    }
    Ok(None)
}

pub fn check(o: &Options) -> Result<Verdict> {
    Ok(check_ex(o)?.0)
}

/// Like `check`, plus an EVALUATION-ONLY view: the view that applies exactly the column-level REPAIR decisions (every other column passed
/// through under its own name), built even when another column quarantines the batch. Used by the E1 harness to score column-level
/// correctness; the product never applies it (a quarantined batch is not repaired).
pub fn check_ex(o: &Options) -> Result<(Verdict, Option<String>)> {
    let db = Db::open_mem()?;
    let (so, sn) = (Source::parse(&o.old)?, Source::parse(&o.new)?);
    db.load(REF, &so)?;
    db.load(NEW, &sn)?;
    let (rc, nc) = (db.columns(REF)?, db.columns(NEW)?);
    let old_info = InputInfo { source: o.old.clone(), digest: file_digest(&so.path)?, rows: db.row_count(REF)?, columns: rc.iter().map(|c| c.name.clone()).collect() };
    let new_info = InputInfo { source: o.new.clone(), digest: file_digest(&sn.path)?, rows: db.row_count(NEW)?, columns: nc.iter().map(|c| c.name.clone()).collect() };

    // ---- registered queries
    let (qtext, queries) = match &o.queries {
        Some(p) => {
            let t = std::fs::read_to_string(p).with_context(|| format!("read queries {p}"))?;
            let qs = split_statements(&t);
            (t, qs)
        }
        None => (String::new(), vec![]),
    };
    let default_all = queries.is_empty();
    let qinfo = QueryInfo { count: queries.len() as u32, digest: blake3::hash(qtext.as_bytes()).to_hex().to_string(), default_all_columns: default_all, table_name: o.qtable.clone() };
    let qlow = qtext.to_ascii_lowercase();
    let read_by = |name: &str| default_all || reads_column(&qlow, name);

    // ---- history envelope
    let hist = match &o.history {
        Some(h) if !o.ablate.no_envelope => load_history(h)?,
        _ => HashMap::new(),
    };

    // ---- key
    let mut keyrep = KeyReport { column: None, source: "none".into(), valid: false, witnesses: 0, column_agreement: vec![], reason: Some("no key column unique in both deliveries".into()) };
    if let Some(k) = &o.key {
        keyrep = db.key_validity(k, "declared", &rc, &nc, o.m_min)?;
    } else {
        let cands = db.key_candidates(&rc, &nc)?;
        let mut first: Option<KeyReport> = None;
        for (k, _) in cands {
            let r = db.key_validity(&k, "discovered", &rc, &nc, o.m_min)?;
            if r.valid {
                keyrep = r;
                first = None;
                break;
            }
            first.get_or_insert(r);
        }
        if let Some(f) = first {
            keyrep = f;
        }
    }
    let key = if keyrep.valid { keyrep.column.clone() } else { None };

    let unchanged: Vec<bool> = rc
        .iter()
        .map(|c| match nc.iter().find(|n| n.name == c.name) {
            Some(n) if n.db_type == c.db_type => db.column_digest(REF, c).ok() == db.column_digest(NEW, n).ok(),
            _ => false,
        })
        .collect();

    // ---- witnesses and per-column analysis
    let mut outcomes: Vec<Outcome> = vec![Outcome::Digest; rc.len()];
    let mut stats_cache: Vec<(u64, u64, f64)> = vec![(0, 0, 0.0); rc.len()]; // (m_witness, informative, rho)
    let mut w = Witnesses::default();
    if let Some(k) = &key {
        w = db.fetch_witnesses(k, &rc, &nc)?;
        let m = w.keys.len() as u64;
        for (ai, a) in rc.iter().enumerate() {
            if unchanged[ai] {
                continue;
            }
            let x = &w.r[ai];
            let rho = if o.ablate.no_envelope { 0.0 } else { hist.get(&a.name).copied().unwrap_or(o.rho_default) };
            let xs = if a.kind.numeric() { xstats_num(&x.num) } else { xstats_txt(&x.txt) };
            stats_cache[ai] = (m, xs.informative, rho);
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
                    let opts = CatOpts { allow_recode: ref_domain.is_some(), min_code_support: o.min_code_support, ref_domain: ref_domain.clone(), new_domain };
                    let mut cc = cat_cands(&x.txt, &y.txt, nj, &b.name, &opts);
                    if a.kind.numeric() && b.kind.numeric() {
                        cc.retain(|c| !matches!(c.t.core, Core::Identity)); // numeric path already covers identity/sentinel
                    }
                    cands.extend(cc);
                }
            }
            let (m_all, m_held) = (m, m / 2);
            let (al_all, al_held) = (allowed_conflicts(m_all, rho), allowed_conflicts(m_held, rho));
            let consistent: Vec<Cand> = cands.iter().filter(|c| c.conf_held <= al_held && c.conf_all <= al_all).cloned().collect();
            // coverage reason for a candidate (None = ok)
            let sent_legit = |c: &Cand| -> Result<Option<String>> {
                if let Some(s) = &c.t.null_to {
                    let q = quote_ident(&a.name);
                    let n = if a.kind.numeric() {
                        let micro = (s.parse::<f64>().unwrap_or(f64::NAN) * 1e6).round() as i64;
                        db.scalar_i64(&format!("SELECT count(*) FROM {REF} WHERE CAST(ROUND(CAST({q} AS DOUBLE) * 1000000) AS BIGINT) = {micro}"))?
                    } else {
                        db.scalar_i64(&format!("SELECT count(*) FROM {REF} WHERE CAST({q} AS VARCHAR) = {}", quote_str(s)))?
                    };
                    if n > 0 {
                        return Ok(Some(format!("sentinel '{s}' also occurs {n} times as a legitimate value in the reference column")));
                    }
                    if xs.null_rows < o.min_code_support {
                        return Ok(Some(format!("sentinel observed on only {} witness rows", xs.null_rows)));
                    }
                }
                Ok(None)
            };
            let coverage = |c: &Cand| -> Result<Option<String>> {
                if o.ablate.no_coverage {
                    return Ok(None);
                }
                if xs.informative < o.m_min {
                    return Ok(Some(format!("only {} informative witnesses (< m_min {})", xs.informative, o.m_min)));
                }
                if matches!(c.t.core, Core::Scale { .. } | Core::Affine { .. }) && xs.distinct_nonzero < 2 {
                    return Ok(Some("fewer than 2 distinct non-zero witness values: scale not identifiable".into()));
                }
                if let Some(r) = &c.incomplete {
                    return Ok(Some(format!("incomplete: {r}")));
                }
                sent_legit(c)
            };
            let ident = consistent.iter().find(|c| c.new_name == a.name && c.t.is_identity());
            if let Some(c) = ident {
                outcomes[ai] = Outcome::Pass(c.clone());
                continue;
            }
            let reps: Vec<Cand> = consistent.iter().filter(|c| c.t.in_vocabulary() && !(c.new_name == a.name && c.t.is_identity())).cloned().collect();
            let diags: Vec<&Cand> = consistent.iter().filter(|c| !c.t.in_vocabulary()).collect();
            let mut cl = Clauses { explained: Some(!consistent.is_empty()), ..Default::default() };
            if reps.is_empty() {
                let dropped = !nc.iter().any(|n| n.name == a.name);
                if !diags.is_empty() {
                    let d = diags[0];
                    cl.coverage = Some(coverage(d)?.is_none());
                    cl.uniqueness_mod_q = Some(diags.len() == 1);
                    cl.lossless = Some(false);
                    let reason = format!(
                        "explained by {} on {:.2}% of {} witnesses, but it is not a known unit/offset in the repair vocabulary (a definition change is never auto-repaired)",
                        d.t.describe(), 100.0 * (1.0 - d.conf_all as f64 / d.m_all as f64), d.m_all
                    );
                    let surv = diags.iter().map(|d| hdesc(&a.name, d, false, Some("diagnostic fit, not in vocabulary".into()))).collect();
                    outcomes[ai] = Outcome::Fail { reason, surviving: surv, clauses: cl, dropped };
                } else {
                    let best = cands.iter().filter(|c| !(c.new_name != a.name && false)).min_by_key(|c| c.conf_all);
                    let reason = if dropped {
                        format!("column '{}' is absent from the new delivery and no other column explains it (dropped)", a.name)
                    } else {
                        format!(
                            "no member of the transform algebra explains the witnesses{}",
                            best.map(|b| format!(" (best partial: {} with {}/{} conflicts)", hdesc(&a.name, b, false, None).description, b.conf_all, b.m_all)).unwrap_or_default()
                        )
                    };
                    cl.explained = Some(false);
                    outcomes[ai] = Outcome::Fail { reason, surviving: vec![], clauses: cl, dropped };
                }
                continue;
            }
            // coverage on repairable candidates
            let mut ok: Vec<Cand> = vec![];
            let mut first_cov_fail: Option<String> = None;
            for r in &reps {
                match coverage(r)? {
                    None => ok.push(r.clone()),
                    Some(reason) => {
                        first_cov_fail.get_or_insert(reason);
                    }
                }
            }
            if ok.is_empty() {
                cl.coverage = Some(false);
                let surv = reps.iter().map(|r| hdesc(&a.name, r, false, first_cov_fail.clone())).collect();
                outcomes[ai] = Outcome::Fail { reason: format!("coverage clause failed: {}", first_cov_fail.unwrap_or_default()), surviving: surv, clauses: cl, dropped: false };
            } else if ok.len() == 1 {
                outcomes[ai] = Outcome::Repair(ok.remove(0));
            } else {
                outcomes[ai] = Outcome::Ambiguous(ok);
            }
        }
    }

    // ---- exclusivity of the matching: a new column may be claimed by only one reference column
    let claimed = |o: &Outcome| -> Option<Vec<usize>> {
        match o {
            Outcome::Pass(c) | Outcome::Repair(c) => Some(vec![c.new_idx]),
            _ => None,
        }
    };
    let mut owner: HashMap<usize, Vec<usize>> = HashMap::new();
    for (ai, o) in outcomes.iter().enumerate() {
        if let Some(ns) = claimed(o) {
            for n in ns {
                owner.entry(n).or_default().push(ai);
            }
        }
    }
    for (n, owners) in &owner {
        if owners.len() > 1 && !o.ablate.no_uniqueness {
            for &ai in owners {
                outcomes[ai] = Outcome::Fail {
                    reason: format!("matching is not unique: reference columns {:?} all claim new column '{}'", owners.iter().map(|i| rc[*i].name.as_str()).collect::<Vec<_>>(), nc[*n].name),
                    surviving: vec![],
                    clauses: Clauses { explained: Some(true), uniqueness_mod_q: Some(false), ..Default::default() },
                    dropped: false,
                };
            }
        }
    }

    // ---- plan builder (current choice per column)
    let build_plans = |outs: &[Outcome], pick: Option<(usize, &Cand)>| -> Vec<ColPlan> {
        rc.iter()
            .enumerate()
            .map(|(ai, a)| {
                let same = nc.iter().find(|n| n.name == a.name).map(|n| (n.clone(), Transform::identity()));
                let src = match (&outs[ai], pick) {
                    (_, Some((pi, c))) if pi == ai => Some((nc[c.new_idx].clone(), c.t.clone())),
                    (Outcome::Pass(c), _) | (Outcome::Repair(c), _) => Some((nc[c.new_idx].clone(), c.t.clone())),
                    (Outcome::Ambiguous(v), _) => Some((nc[v[0].new_idx].clone(), v[0].t.clone())),
                    (Outcome::Digest, _) => same,
                    (Outcome::Fail { .. }, _) => same,
                };
                ColPlan { ref_col: a.clone(), src }
            })
            .collect()
    };

    // ---- uniqueness modulo Q for ambiguous columns (replay signature of each alternative)
    if key.is_some() {
        for ai in 0..rc.len() {
            if let Outcome::Ambiguous(alts) = outcomes[ai].clone() {
                if o.ablate.no_uniqueness {
                    outcomes[ai] = Outcome::Repair(alts[0].clone());
                    continue;
                }
                let a = &rc[ai];
                let surv: Vec<HypothesisDesc> = alts.iter().map(|c| hdesc(&a.name, c, true, None)).collect();
                if !read_by(&a.name) {
                    outcomes[ai] = Outcome::Fail {
                        reason: format!("{} hypotheses survive and no registered query reads '{}': left unrepaired, flagged uncertified", alts.len(), a.name),
                        surviving: surv,
                        clauses: Clauses { explained: Some(true), coverage: Some(true), uniqueness_mod_q: Some(true), ..Default::default() },
                        dropped: false,
                    };
                    continue;
                }
                // signatures are computed over the WHOLE new delivery (alternatives that agree on witnesses may differ elsewhere)
                let keys: Vec<String> = db
                    .rows_str(&format!("SELECT CAST({} AS VARCHAR) FROM {NEW}", quote_ident(key.as_ref().unwrap())), 1)?
                    .into_iter()
                    .filter_map(|r| r[0].clone())
                    .collect();
                let mut sigs = vec![];
                for alt in &alts {
                    let plans = build_plans(&outcomes, Some((ai, alt)));
                    sigs.push(replay(&db, key.as_ref().unwrap(), &o.qtable, &queries, &plans, &keys)?.new_side);
                }
                if sigs.windows(2).all(|p| p[0] == p[1]) {
                    outcomes[ai] = Outcome::Repair(alts[0].clone());
                } else {
                    outcomes[ai] = Outcome::Fail {
                        reason: format!("{} non-Q-equivalent hypotheses survive (uniqueness modulo registered queries fails); refusing to pick one", alts.len()),
                        surviving: surv,
                        clauses: Clauses { explained: Some(true), coverage: Some(true), uniqueness_mod_q: Some(false), ..Default::default() },
                        dropped: false,
                    };
                }
            }
        }
    }

    // ---- mixed-regime check on the columns that were accepted (PASS identity or REPAIR)
    let mut mixed: Vec<Option<String>> = vec![None; rc.len()];
    if let Some(k) = &key {
        for ai in 0..rc.len() {
            if let Outcome::Pass(c) | Outcome::Repair(c) = &outcomes[ai] {
                mixed[ai] = mixed_regime(&db, k, &rc[ai], &nc[c.new_idx], o.m_min)?;
            }
        }
    }

    // ---- column verdicts (pre-replay)
    let mut cols: Vec<ColumnVerdict> = vec![];
    for (ai, a) in rc.iter().enumerate() {
        let read = read_by(&a.name);
        let (m, inf, rho) = stats_cache[ai];
        let mut cv = ColumnVerdict {
            column: a.name.clone(), kind: a.kind, decision: Decision::Pass, evidence_tier: "A".into(), read_by_queries: read, repair: None, surviving: vec![],
            clauses: Clauses::default(), m_witness: m, m_informative: inf, conflicts: 0, rho_plus: rho, reason: None, flags: vec![], sample_pairs: vec![],
        };
        let quarantine_or_uncertify = |cv: &mut ColumnVerdict, reason: String| {
            if read {
                cv.decision = Decision::Quarantine;
                cv.reason = Some(reason);
            } else {
                cv.decision = Decision::Pass;
                cv.flags.push("uncertified".into());
                cv.reason = Some(format!("not read by any registered query; {reason}"));
            }
        };
        match &outcomes[ai] {
            Outcome::Digest => {
                if unchanged[ai] {
                    cv.evidence_tier = "digest".into();
                    cv.clauses.explained = Some(true);
                } else {
                    cv.evidence_tier = "none".into();
                    let why = keyrep.reason.clone().unwrap_or_else(|| "no valid key".into());
                    quarantine_or_uncertify(&mut cv, format!("column changed and there is no witness evidence ({why}); marginal tiers (B/C) are not implemented in M1"));
                }
            }
            Outcome::Pass(c) => {
                cv.conflicts = c.conf_all;
                cv.clauses.explained = Some(true);
                cv.clauses.coverage = Some(inf >= o.m_min);
                if inf < o.m_min {
                    cv.flags.push("uncertified".into());
                    cv.reason = Some(format!("identity is consistent but only {inf} informative witnesses (< m_min {})", o.m_min));
                }
                if c.conf_all > 0 {
                    cv.flags.push("natural_revisions".into());
                }
                cv.sample_pairs = sample_pairs(&w.r[ai], &w.n[c.new_idx], 3);
            }
            Outcome::Repair(c) => {
                cv.decision = Decision::Repair;
                cv.conflicts = c.conf_all;
                cv.clauses = Clauses { explained: Some(true), coverage: Some(true), uniqueness_mod_q: Some(true), lossless: Some(true), replay: None };
                cv.repair = Some(hdesc(&a.name, c, true, None));
                cv.sample_pairs = sample_pairs(&w.r[ai], &w.n[c.new_idx], 3);
            }
            Outcome::Ambiguous(_) => unreachable!("resolved above"),
            Outcome::Fail { reason, surviving, clauses, dropped } => {
                cv.clauses = clauses.clone();
                cv.surviving = surviving.clone();
                if *dropped {
                    cv.flags.push(if read { "dropped".into() } else { "dropped_not_read".into() });
                }
                if *dropped && !read {
                    cv.decision = Decision::Pass;
                    cv.reason = Some(reason.clone());
                } else {
                    quarantine_or_uncertify(&mut cv, reason.clone());
                }
            }
        }
        if let Some(mr) = &mixed[ai] {
            cv.surviving.clear();
            cv.repair = None;
            cv.clauses.explained = Some(false);
            cv.flags.retain(|f| f != "natural_revisions");
            quarantine_or_uncertify(&mut cv, mr.clone());
        }
        cols.push(cv);
    }

    // ---- replay (clause v) when nothing gates the batch and something is repaired
    let gating = cols.iter().any(|c| c.decision == Decision::Quarantine);
    let any_repair = cols.iter().any(|c| c.decision == Decision::Repair);
    let mut replay_info = None;
    let mut repair_sql = None;
    let mut batch_reasons: Vec<String> = vec![];
    if let (Some(k), true, false) = (&key, any_repair, gating) {
        // rows that conflict under any accepted hypothesis (natural revisions) are excluded from the replay
        let n = w.keys.len();
        let mut bad = vec![false; n];
        for out in &outcomes {
            if let Outcome::Pass(c) | Outcome::Repair(c) = out {
                for i in 0..n {
                    bad[i] |= c.mask[i];
                }
            }
        }
        let keys_ok: Vec<String> = w.keys.iter().zip(&bad).filter(|(_, b)| !**b).map(|(k, _)| k.clone()).collect();
        let excluded = (n - keys_ok.len()) as u64;
        let plans = build_plans(&outcomes, None);
        let r = replay(&db, k, &o.qtable, &queries, &plans, &keys_ok)?;
        replay_info = Some(ReplayInfo { queries: if queries.is_empty() { 1 } else { queries.len() as u32 }, rows_replayed: r.rows, rows_excluded_conflicting: excluded, equal: r.equal });
        for c in cols.iter_mut().filter(|c| c.decision == Decision::Repair) {
            c.clauses.replay = Some(r.equal);
            if !r.equal && !o.ablate.no_replay {
                c.decision = Decision::Quarantine;
                c.reason = Some(format!("replay clause failed: {}", r.details.join("; ")));
            }
        }
        if r.equal || o.ablate.no_replay {
            let from = sn.from_expr();
            repair_sql = Some(view_sql(&format!("{}__repaired", o.qtable), &plans, &nc, &from));
        } else {
            batch_reasons.push("replay of registered queries on the repaired witnesses differs from the reference".into());
        }
    } else if any_repair && gating {
        batch_reasons.push("repairs not replayed because another column is quarantined".into());
    }

    // ---- batch roll-up
    let quarantined: Vec<String> = cols.iter().filter(|c| c.decision == Decision::Quarantine).map(|c| c.column.clone()).collect();
    let repaired: Vec<String> = cols.iter().filter(|c| c.decision == Decision::Repair).map(|c| c.column.clone()).collect();
    let uncertified: Vec<String> = cols.iter().filter(|c| c.flags.iter().any(|f| f == "uncertified" || f == "dropped_not_read")).map(|c| c.column.clone()).collect();
    let decision = if !quarantined.is_empty() { Decision::Quarantine } else if !repaired.is_empty() { Decision::Repair } else { Decision::Pass };
    if !keyrep.valid {
        batch_reasons.push(format!("witness tier disabled: {}", keyrep.reason.clone().unwrap_or_default()));
    }
    for c in cols.iter().filter(|c| c.decision == Decision::Quarantine) {
        batch_reasons.push(format!("{}: {}", c.column, c.reason.clone().unwrap_or_default()));
    }
    let eval_view = if cols.iter().any(|c| c.decision == Decision::Repair) {
        let plans: Vec<ColPlan> = rc
            .iter()
            .enumerate()
            .map(|(ai, a)| {
                let same = nc.iter().find(|n| n.name == a.name).map(|n| (n.clone(), Transform::identity()));
                let src = match (&outcomes[ai], cols[ai].decision) {
                    (Outcome::Repair(c), Decision::Repair) => Some((nc[c.new_idx].clone(), c.t.clone())),
                    _ => same,
                };
                ColPlan { ref_col: a.clone(), src }
            })
            .collect();
        Some(view_sql(&format!("{}__repaired", o.qtable), &plans, &nc, &sn.from_expr()))
    } else {
        None
    };
    let cfg_str = format!("{:?}", o);
    let verdict = Verdict {
        schema: SCHEMA_VERSION.into(),
        tool_version: env!("CARGO_PKG_VERSION").into(),
        old: old_info,
        new: new_info,
        key: keyrep,
        queries: qinfo,
        config: ConfigInfo { m_min: o.m_min, min_code_support: o.min_code_support, rho_plus_default: o.rho_default, history: o.history.clone(), config_hash: blake3::hash(cfg_str.as_bytes()).to_hex().to_string() },
        batch: BatchVerdict { decision, reasons: batch_reasons, repaired_columns: repaired, quarantined_columns: quarantined, uncertified_columns: uncertified },
        columns: cols,
        replay: replay_info,
        repair_sql: if decision == Decision::Repair { repair_sql } else { None },
    };
    Ok((verdict, eval_view))
}

/// Run all registered queries on the repaired view over the WHOLE new delivery and on a truth table; used by tests/acceptance.
pub fn report_on_view(db: &Db, view_sql_text: &str, view: &str, qtable: &str, queries: &[String]) -> Result<Vec<Vec<String>>> {
    db.exec(view_sql_text)?;
    let ref_cols = db.columns(view)?;
    let norm: Vec<String> = ref_cols
        .iter()
        .map(|c| {
            let q = quote_ident(&c.name);
            if c.kind == Kind::Num { format!("CAST({q} AS DECIMAL(24,6)) AS {q}") } else { q }
        })
        .collect();
    db.exec(&format!("CREATE OR REPLACE TEMP VIEW {} AS SELECT {} FROM {}", quote_ident(qtable), norm.join(", "), quote_ident(view)))?;
    let mut out = vec![];
    for q in queries {
        out.push(db.canon_query(q)?);
    }
    db.exec(&format!("DROP VIEW IF EXISTS {}", quote_ident(qtable)))?;
    Ok(out)
}
