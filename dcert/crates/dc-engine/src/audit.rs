//! AUDIT findings (PLAN_A section 1; MEAS-A measurement core): value changes on records whose declared version fields did not move.
//!
//! Definitions (fixed before any measurement; PLAN_A section 2):
//!   - a *cell change* = the value of a data column differs between the old and the new delivery for the same key (NULL-aware: NULL vs value counts);
//!   - E (declared edit) = the record's edit clock (`last_modified_t` by default) differs between the deliveries;
//!   - U1 = cell change on a record whose EDIT CLOCK did not move;
//!   - U1r = U1 and the revision counter (`rev`) did not move either;
//!   - U2 = cell change on a record where NO version field moved (edit clock, `rev`, `last_updated_t`).
//! Version columns are metadata, never audited as data. Cell changes on U1 records are labelled by kind (`classify_cell`).
//!
//! Review fix (2026-11-19, before any measurement): USAGE-STATISTICS fields (`AuditCfg::stat_fields`; for OpenFoodFacts the scan counters) are
//! refreshed by a batch job and are not expected to follow the edit clock. They are counted and reported per field (`FieldAudit::stat`), but are
//! EXCLUDED from every total (U1 / U1r / U2 cells and records, `by_kind`) and from the cell list the blind sample is drawn from. Otherwise a counter
//! refresh alone would make every pair "positive". Base rates are reported too: how many UNEDITED records had `last_updated_t` / `rev` moved at all,
//! so that "the processing clock moved on the changed records" can be compared with "it moves on everything".
use crate::stats::cp_upper;
use anyhow::{bail, Result};
use dc_core::{quote_ident, Kind};
use dc_io::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuditCfg {
    pub key: String,
    /// the edit clock(s): a record is "edited" when any of them differs
    pub edit_clock: Vec<String>,
    /// further declared version fields (U1r / U2 only)
    pub other_clocks: Vec<String>,
    /// metadata columns that are never audited as data (clocks are added automatically)
    pub skip: Vec<String>,
    /// integer columns that are categories (label changes `recode`, not `recount`)
    pub int_as_category: Vec<String>,
    /// usage-statistics fields: reported per field, excluded from all totals and from the sample (see the module comment)
    pub stat_fields: Vec<String>,
    pub examples_per_cell: usize,
}
impl AuditCfg {
    pub fn off(key: &str) -> AuditCfg {
        AuditCfg {
            key: key.into(),
            edit_clock: vec!["last_modified_t".into()],
            other_clocks: vec!["rev".into(), "last_updated_t".into()],
            skip: vec!["last_modified_by".into(), "_bucket".into(), "_grp".into()],
            int_as_category: vec!["nova_group".into()],
            stat_fields: vec!["scans_n".into(), "unique_scans_n".into()],
            examples_per_cell: 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CellKind {
    PrecisionChange,
    ConstantFactor,
    Recount,
    NullBackfill,
    NullOut,
    Recode,
    Other,
}
impl CellKind {
    pub const ALL: [CellKind; 7] = [CellKind::PrecisionChange, CellKind::ConstantFactor, CellKind::Recount, CellKind::NullBackfill, CellKind::NullOut, CellKind::Recode, CellKind::Other];
    pub fn name(self) -> &'static str {
        match self {
            CellKind::PrecisionChange => "precision_change",
            CellKind::ConstantFactor => "constant_factor",
            CellKind::Recount => "recount",
            CellKind::NullBackfill => "null_backfill",
            CellKind::NullOut => "null_out",
            CellKind::Recode => "recode",
            CellKind::Other => "other",
        }
    }
}

/// The written rule the independent adjudicator applies (shipped inside every blind sample file). It is the definition of `classify_cell` in words;
/// the adjudication therefore checks that the detector implements the stated rule on real cells. It cannot say WHY a value changed.
pub const TAXONOMY_ORDER: &str = "Apply the first definition that fits, in this order: null_backfill, null_out, recode, (any change of a Date column is `other`), then for type Int: constant_factor, else recount; for type Num: precision_change, else constant_factor, else other.";
pub const TAXONOMY: [(&str, &str); 7] = [
    ("null_backfill", "old is missing (null) and new is present; any column type"),
    ("null_out", "old is present and new is missing (null); any column type"),
    ("recode", "column type Text or IntCategory: one category label changed to another label"),
    ("constant_factor", "column type Int or Num: one value is the other times 10, 100, 1000, 10000, 100000 or 1000000 and neither is zero (for Num only if it is not a precision_change)"),
    ("recount", "column type Int: an integer changed to another integer and it is not a constant_factor"),
    ("precision_change", "column type Num: both are plain decimals with a different number of decimals (trailing zeros ignored) and the value with more decimals, rounded half away from zero to the other's number of decimals, equals the other (423 -> 423.0769, 2.54 -> 2.5)"),
    ("other", "none of the above: every change of a Date column, and Num changes that are neither precision_change nor constant_factor"),
];
/// column type shown to the adjudicator: the detected kind, except that integer category columns are named as such
pub fn blind_column_type(cfg: &AuditCfg, column: &str, kind: &str) -> String {
    if cfg.int_as_category.iter().any(|c| c == column) { "IntCategory".into() } else { kind.to_string() }
}
pub fn blind_instructions(out_file: &str) -> String {
    format!("Label every cell change with exactly one kind from `taxonomy`, using only the column name, its type and the old / new values. {TAXONOMY_ORDER} Do not guess causes. Write {{\"labels\": {{\"<id>\": \"<kind>\"}}}} to {out_file}.")
}

/// decimal text -> (micro-units * 1, number of decimals after trimming trailing zeros). None if not a plain decimal.
pub fn parse_dec(s: &str) -> Option<(i128, u32)> {
    let s = s.trim();
    if s.is_empty() || s.contains(['e', 'E']) {
        return None;
    }
    let (neg, body) = match s.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let (ip, fp) = match body.split_once('.') {
        Some((i, f)) => (i, f.trim_end_matches('0')),
        None => (body, ""),
    };
    if ip.is_empty() && fp.is_empty() || !ip.chars().all(|c| c.is_ascii_digit()) || !fp.chars().all(|c| c.is_ascii_digit()) || fp.len() > 12 {
        return None;
    }
    let dec = fp.len() as u32;
    let mut v: i128 = ip.parse::<i128>().unwrap_or(0);
    for _ in 0..12 {
        v *= 10;
    }
    let frac: i128 = if fp.is_empty() { 0 } else { fp.parse::<i128>().ok()? * 10i128.pow(12 - dec) };
    v += frac;
    Some((if neg { -v } else { v }, dec))
}
/// round a 1e-12 fixed-point value to `d` decimals, half away from zero
fn round_to(v: i128, d: u32) -> i128 {
    let unit = 10i128.pow(12 - d);
    let a = v.abs();
    let r = (a + unit / 2) / unit * unit;
    if v < 0 { -r } else { r }
}
fn is_pow10_ratio(old: i128, new: i128) -> bool {
    if old == 0 || new == 0 || old == new {
        return false;
    }
    for k in 1..=6u32 {
        let p = 10i128.pow(k);
        if new == old * p || old == new * p {
            return true;
        }
    }
    false
}

/// Label one cell change. `old` / `new` are the cell texts (None = NULL); `kind` is the column kind. `int_cat`: integer column that is a category.
pub fn classify_cell(kind: Kind, int_cat: bool, old: Option<&str>, new: Option<&str>) -> CellKind {
    match (old, new) {
        (None, Some(_)) => return CellKind::NullBackfill,
        (Some(_), None) => return CellKind::NullOut,
        (None, None) => return CellKind::Other,
        _ => {}
    }
    let (o, n) = (old.unwrap(), new.unwrap());
    if kind == Kind::Text {
        return CellKind::Recode;
    }
    if kind == Kind::Date {
        return CellKind::Other;
    }
    if kind == Kind::Int && int_cat {
        return CellKind::Recode;
    }
    let (Some((ov, od)), Some((nv, nd))) = (parse_dec(o), parse_dec(n)) else { return CellKind::Other };
    if kind == Kind::Int {
        return if is_pow10_ratio(ov, nv) { CellKind::ConstantFactor } else { CellKind::Recount };
    }
    // numeric: precision change = the longer representation, rounded to the shorter one's decimals, is the shorter value
    let (p, longv, shortv, longd) = if od <= nd { (od, nv, ov, nd) } else { (nd, ov, nv, od) };
    if longd > p && round_to(longv, p) == shortv {
        return CellKind::PrecisionChange;
    }
    if is_pow10_ratio(ov, nv) {
        return CellKind::ConstantFactor;
    }
    CellKind::Other
}

/// exact two-sided Clopper-Pearson 95% interval
pub fn cp_ci(c: u64, n: u64) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let hi = cp_upper(c, n, 0.025);
    let lo = if c == 0 { 0.0 } else { 1.0 - cp_upper(n - c, n, 0.025) };
    (lo, hi)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FieldAudit {
    pub column: String,
    pub kind: String,
    /// usage-statistics field: not part of any total
    #[serde(default)]
    pub stat: bool,
    pub changed: u64,
    pub changed_on_edited: u64,
    /// U1 cells: changed, edit clock unchanged
    pub u1: u64,
    pub u1r: u64,
    pub u2: u64,
    /// U1 cells by label
    pub by_kind: BTreeMap<String, u64>,
    pub examples: Vec<(String, String, String, String)>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuditReport {
    pub cfg: AuditCfg,
    pub joined: u64,
    pub edited_records: u64,
    pub unedited_records: u64,
    /// unedited records with at least one changed data cell
    pub u1_records: u64,
    pub u1r_records: u64,
    pub u2_records: u64,
    /// U1 records where `last_updated_t` moved although the edit clock did not
    pub u1_records_updated_t_moved: u64,
    /// base rates over ALL unedited records (changed or not): `last_updated_t` moved / `rev` moved although the edit clock did not
    #[serde(default)]
    pub unedited_updated_t_moved: u64,
    #[serde(default)]
    pub unedited_rev_moved: u64,
    /// the further version fields that exist in both deliveries (U1r / U2 are only meaningful when `rev` and `last_updated_t` are both listed)
    #[serde(default)]
    pub other_clocks_present: Vec<String>,
    pub fields: Vec<FieldAudit>,
    pub u1_cells: u64,
    pub u2_cells: u64,
    pub by_kind: BTreeMap<String, u64>,
    /// every labelled U1 cell is also available to the sampler: (key, column, kind label, old, new)
    #[serde(skip)]
    pub cells: Vec<(String, String, CellKind, Option<String>, Option<String>)>,
}
impl AuditReport {
    pub fn u1_record_share(&self) -> (u64, u64, f64, (f64, f64)) {
        let c = cp_ci(self.u1_records, self.unedited_records);
        (self.u1_records, self.unedited_records, if self.unedited_records == 0 { f64::NAN } else { self.u1_records as f64 / self.unedited_records as f64 }, c)
    }
    pub fn field_share(&self, f: &FieldAudit) -> (f64, (f64, f64)) {
        (if self.unedited_records == 0 { f64::NAN } else { f.u1 as f64 / self.unedited_records as f64 }, cp_ci(f.u1, self.unedited_records))
    }
}

fn colvec(db: &Db, alias: &str) -> Result<Vec<ColInfo>> {
    db.columns(alias)
}

/// Audit old -> new. `cfg.key` must be a unique key of both files.
pub fn audit(old: &str, new: &str, cfg: &AuditCfg) -> Result<AuditReport> {
    let db = Db::open_mem()?;
    db.load(REF, &Source::parse(old)?)?;
    db.load(NEW, &Source::parse(new)?)?;
    audit_loaded(&db, cfg)
}
pub fn audit_loaded(db: &Db, cfg: &AuditCfg) -> Result<AuditReport> {
    let (rc, nc) = (colvec(db, REF)?, colvec(db, NEW)?);
    let has = |v: &[ColInfo], n: &str| v.iter().any(|c| c.name == n);
    for ec in &cfg.edit_clock {
        if !has(&rc, ec) || !has(&nc, ec) {
            bail!("edit clock column '{ec}' missing in one of the deliveries");
        }
    }
    let other: Vec<&String> = cfg.other_clocks.iter().filter(|c| has(&rc, c) && has(&nc, c)).collect();
    let mut meta: Vec<&String> = cfg.edit_clock.iter().chain(cfg.other_clocks.iter()).chain(cfg.skip.iter()).collect();
    meta.push(&cfg.key);
    let data: Vec<&ColInfo> = rc.iter().filter(|c| !meta.contains(&&c.name) && nc.iter().any(|n| n.name == c.name)).collect();
    let kq = quote_ident(&cfg.key);
    let dist = |c: &str| format!("r.{q} IS DISTINCT FROM n.{q}", q = quote_ident(c));
    let ek = format!("({})", cfg.edit_clock.iter().map(|c| dist(c)).collect::<Vec<_>>().join(" OR "));
    let rev_moved = if other.iter().any(|c| c.as_str() == "rev") { dist("rev") } else { "FALSE".into() };
    let any_other = if other.is_empty() { "FALSE".to_string() } else { format!("({})", other.iter().map(|c| dist(c)).collect::<Vec<_>>().join(" OR ")) };
    let ut_moved = if other.iter().any(|c| c.as_str() == "last_updated_t") { dist("last_updated_t") } else { "FALSE".into() };
    let join = format!("{REF} r JOIN {NEW} n ON CAST(r.{kq} AS VARCHAR) = CAST(n.{kq} AS VARCHAR)");
    let is_stat = |n: &str| cfg.stat_fields.iter().any(|s| s == n);
    let core: Vec<&&ColInfo> = data.iter().filter(|c| !is_stat(&c.name)).collect();
    let any_chg = if core.is_empty() { "FALSE".to_string() } else { format!("({})", core.iter().map(|c| dist(&c.name)).collect::<Vec<_>>().join(" OR ")) };
    // record-level counters
    let r = db.rows_str(
        &format!(
            "SELECT CAST(count(*) AS VARCHAR), CAST(count(*) FILTER (WHERE {ek}) AS VARCHAR), CAST(count(*) FILTER (WHERE NOT {ek} AND {any_chg}) AS VARCHAR), \
             CAST(count(*) FILTER (WHERE NOT {ek} AND NOT {rev_moved} AND {any_chg}) AS VARCHAR), CAST(count(*) FILTER (WHERE NOT {ek} AND NOT {any_other} AND {any_chg}) AS VARCHAR), \
             CAST(count(*) FILTER (WHERE NOT {ek} AND {ut_moved} AND {any_chg}) AS VARCHAR), CAST(count(*) FILTER (WHERE NOT {ek} AND {ut_moved}) AS VARCHAR), \
             CAST(count(*) FILTER (WHERE NOT {ek} AND {rev_moved}) AS VARCHAR) FROM {join}"
        ),
        8,
    )?;
    let g = |i: usize| r[0][i].as_ref().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let (joined, edited, u1r_, u1rr, u2r, utm) = (g(0), g(1), g(2), g(3), g(4), g(5));
    let mut rep = AuditReport {
        cfg: cfg.clone(),
        joined,
        edited_records: edited,
        unedited_records: joined - edited,
        u1_records: u1r_,
        u1r_records: u1rr,
        u2_records: u2r,
        u1_records_updated_t_moved: utm,
        unedited_updated_t_moved: g(6),
        unedited_rev_moved: g(7),
        other_clocks_present: other.iter().map(|c| c.to_string()).collect(),
        fields: vec![],
        u1_cells: 0,
        u2_cells: 0,
        by_kind: BTreeMap::new(),
        cells: vec![],
    };
    for c in data {
        let q = quote_ident(&c.name);
        let ch = dist(&c.name);
        let cnt = db.rows_str(
            &format!(
                "SELECT CAST(count(*) FILTER (WHERE {ch}) AS VARCHAR), CAST(count(*) FILTER (WHERE {ch} AND {ek}) AS VARCHAR), CAST(count(*) FILTER (WHERE {ch} AND NOT {ek}) AS VARCHAR), \
                 CAST(count(*) FILTER (WHERE {ch} AND NOT {ek} AND NOT {rev_moved}) AS VARCHAR), CAST(count(*) FILTER (WHERE {ch} AND NOT {ek} AND NOT {any_other}) AS VARCHAR) FROM {join}"
            ),
            5,
        )?;
        let gi = |i: usize| cnt[0][i].as_ref().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        let stat = is_stat(&c.name);
        let mut f = FieldAudit { column: c.name.clone(), kind: format!("{:?}", c.kind), stat, changed: gi(0), changed_on_edited: gi(1), u1: gi(2), u1r: gi(3), u2: gi(4), ..Default::default() };
        if f.u1 > 0 {
            let rows = db.rows_str(&format!("SELECT CAST(r.{kq} AS VARCHAR), CAST(r.{q} AS VARCHAR), CAST(n.{q} AS VARCHAR) FROM {join} WHERE {ch} AND NOT {ek} ORDER BY 1"), 3)?;
            let int_cat = cfg.int_as_category.contains(&c.name);
            for row in rows {
                let (k, o, nw) = (row[0].clone().unwrap_or_default(), row[1].clone(), row[2].clone());
                let kind = classify_cell(c.kind, int_cat, o.as_deref(), nw.as_deref());
                *f.by_kind.entry(kind.name().to_string()).or_default() += 1;
                if !stat {
                    *rep.by_kind.entry(kind.name().to_string()).or_default() += 1;
                }
                if f.examples.len() < cfg.examples_per_cell * 2 && f.examples.iter().filter(|e| e.0 == kind.name()).count() < cfg.examples_per_cell {
                    f.examples.push((kind.name().to_string(), k.clone(), o.clone().unwrap_or_else(|| "NULL".into()), nw.clone().unwrap_or_else(|| "NULL".into())));
                }
                if !stat {
                    rep.cells.push((k, c.name.clone(), kind, o, nw));
                }
            }
        }
        if !stat {
            rep.u1_cells += f.u1;
            rep.u2_cells += f.u2;
        }
        rep.fields.push(f);
    }
    Ok(rep)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_decimals() {
        assert_eq!(parse_dec("423.0"), Some((423_000_000_000_000, 0)));
        assert_eq!(parse_dec("423.0769"), Some((423_076_900_000_000, 4)));
        assert_eq!(parse_dec("-0.5"), Some((-500_000_000_000, 1)));
        assert_eq!(parse_dec("1e5"), None);
        assert_eq!(parse_dec("abc"), None);
    }
    #[test]
    fn precision_change_both_directions_and_rounding() {
        // the post-mortem examples: stored precision changed
        assert_eq!(classify_cell(Kind::Num, false, Some("423.0"), Some("423.0769")), CellKind::PrecisionChange);
        assert_eq!(classify_cell(Kind::Num, false, Some("417.0"), Some("416.6667")), CellKind::PrecisionChange);
        assert_eq!(classify_cell(Kind::Num, false, Some("416.6667"), Some("417")), CellKind::PrecisionChange);
        assert_eq!(classify_cell(Kind::Num, false, Some("2.5"), Some("2.54")), CellKind::PrecisionChange);
        // a genuine value change with the same number of decimals is not a precision change
        assert_eq!(classify_cell(Kind::Num, false, Some("2.5"), Some("2.6")), CellKind::Other);
        // longer representation does not round to the shorter value
        assert_eq!(classify_cell(Kind::Num, false, Some("2.5"), Some("2.71")), CellKind::Other);
    }
    #[test]
    fn recount_backfill_nullout_factor_recode() {
        assert_eq!(classify_cell(Kind::Int, false, Some("12"), Some("9")), CellKind::Recount);
        assert_eq!(classify_cell(Kind::Int, false, Some("25"), Some("17")), CellKind::Recount);
        assert_eq!(classify_cell(Kind::Num, false, None, Some("1.5")), CellKind::NullBackfill);
        assert_eq!(classify_cell(Kind::Text, false, None, Some("a")), CellKind::NullBackfill);
        assert_eq!(classify_cell(Kind::Num, false, Some("1.5"), None), CellKind::NullOut);
        assert_eq!(classify_cell(Kind::Num, false, Some("1.5"), Some("1500")), CellKind::ConstantFactor);
        assert_eq!(classify_cell(Kind::Num, false, Some("1500"), Some("1.5")), CellKind::ConstantFactor);
        assert_eq!(classify_cell(Kind::Text, false, Some("a"), Some("b")), CellKind::Recode);
        assert_eq!(classify_cell(Kind::Int, true, Some("1"), Some("3")), CellKind::Recode);
        assert_eq!(classify_cell(Kind::Date, false, Some("2020-01-01"), Some("2020-01-02")), CellKind::Other);
    }
    #[test]
    fn cp_interval_contains_estimate() {
        let (lo, hi) = cp_ci(5, 100);
        assert!(lo < 0.05 && 0.05 < hi && lo > 0.01 && hi < 0.12);
        assert_eq!(cp_ci(0, 10).0, 0.0);
        assert_eq!(cp_ci(0, 0), (0.0, 1.0));
    }
}
