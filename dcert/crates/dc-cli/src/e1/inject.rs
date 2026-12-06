//! Drift injection on real columns, as SQL over a `stage` table: panel columns of the clean new delivery + `_grp` (0..5) + `_fresh` (row absent from the reference).
//! 9 in-algebra / refusal-expected families (the E0 taxonomy D1..D9) and 4 out-of-algebra families (O1..O4). Ground truth = the clean `stage` columns.
use super::*;
use dc_core::{quote_ident, Kind};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Family {
    D1, D2, D3, D4, D5, D6, D7, D8, D9, O1, O2, O3, O4,
}
impl Family {
    pub const ALL: [Family; 13] = [Family::D1, Family::D2, Family::D3, Family::D4, Family::D5, Family::D6, Family::D7, Family::D8, Family::D9, Family::O1, Family::O2, Family::O3, Family::O4];
    pub fn name(self) -> &'static str {
        match self {
            Family::D1 => "D1_rename", Family::D2 => "D2_scale", Family::D3 => "D3_year_offset", Family::D4 => "D4_recode", Family::D5 => "D5_sentinel",
            Family::D6 => "D6_swap", Family::D7 => "D7_drop", Family::D8 => "D8_rename_scale", Family::D9 => "D9_gross_to_net",
            Family::O1 => "O1_power", Family::O2 => "O2_group_scale", Family::O3 => "O3_row_tax", Family::O4 => "O4_mixed_regime",
        }
    }
    /// repair expected (in-algebra positives)
    pub fn in_algebra(self) -> bool {
        matches!(self, Family::D1 | Family::D2 | Family::D3 | Family::D4 | Family::D5 | Family::D6 | Family::D8)
    }
    /// refusal expected for a column read by Q (D7 drop, D9 definition change)
    pub fn refusal(self) -> bool {
        matches!(self, Family::D7 | Family::D9)
    }
    pub fn out_of_algebra(self) -> bool {
        matches!(self, Family::O1 | Family::O2 | Family::O3 | Family::O4)
    }
}

#[derive(Clone, Debug)]
pub struct Spec {
    pub family: Family,
    /// 1 column, or the 2 columns of a swap
    pub cols: Vec<String>,
    pub seed: u64,
}
impl Spec {
    pub fn id(&self) -> String {
        format!("inj|{}|{}|s{}", self.family.name(), self.cols.join("+"), self.seed)
    }
    pub fn scale_k(&self) -> i32 {
        SCALE_K_BY_SEED[(self.seed as usize - 1) % SCALE_K_BY_SEED.len()]
    }
}

pub struct Built {
    /// select list over `stage` producing the injected new delivery (panel column order, renamed / dropped as the family says)
    pub select: Vec<String>,
    /// SQL counting cells the injection changes (None = structural family, never a no-op)
    pub noop_sql: Option<String>,
}

fn is_num(k: Kind) -> bool {
    k.numeric()
}
fn mult(k: i32) -> String {
    if k >= 0 { format!("* {}.0", 10i64.pow(k as u32)) } else { format!("/ {}.0", 10i64.pow((-k) as u32)) }
}
/// value expression (no alias) of the in-place value families
pub fn value_expr(fam: Family, c: &str, kind: Kind, k: i32) -> String {
    let q = quote_ident(c);
    let d = format!("CAST({q} AS DOUBLE)");
    match fam {
        Family::D2 | Family::D8 => format!("round({d} {}, 6)", mult(k)),
        Family::D9 => format!("round({d} * 0.93, 6)"),
        Family::D5 => if is_num(kind) { format!("COALESCE({q}, -1)") } else { format!("COALESCE({q}, 'N/A')") },
        Family::D4 => format!("'g' || CAST({q} AS VARCHAR)"),
        Family::D3 => format!("CAST({q} + INTERVAL 543 YEAR AS DATE)"),
        Family::O1 => format!("round(sign({d}) * pow(abs({d}), 1.1), 6)"),
        Family::O2 => format!("CASE WHEN _grp % 2 = 0 THEN round({d} * 100.0, 6) ELSE {d} END"),
        Family::O3 => format!("round({d} * CASE _grp % 3 WHEN 0 THEN 1.00 WHEN 1 THEN 1.05 ELSE 1.07 END, 6)"),
        Family::O4 => format!("CASE WHEN _fresh THEN round({d} * 100.0, 6) ELSE {d} END"),
        Family::D1 | Family::D6 | Family::D7 => q,
    }
}

pub fn build(spec: &Spec, panel: &[(String, Kind)]) -> Built {
    let k = spec.scale_k();
    let kind_of = |c: &str| panel.iter().find(|p| p.0 == c).map(|p| p.1).unwrap_or(Kind::Text);
    let mut select = vec![];
    for (name, kind) in panel {
        let target = spec.cols.iter().any(|c| c == name);
        let q = quote_ident(name);
        if !target {
            select.push(q);
            continue;
        }
        match spec.family {
            Family::D1 => select.push(format!("{q} AS {}", quote_ident(&format!("{name}__v2")))),
            Family::D8 => select.push(format!("{} AS {}", value_expr(Family::D8, name, *kind, k), quote_ident(&format!("{name}__v2")))),
            Family::D7 => {}
            Family::D6 => {
                let other = if &spec.cols[0] == name { &spec.cols[1] } else { &spec.cols[0] };
                select.push(format!("{} AS {q}", quote_ident(other)));
            }
            f => select.push(format!("{} AS {q}", value_expr(f, name, *kind, k))),
        }
    }
    let noop_sql = match spec.family {
        Family::D2 | Family::D5 | Family::D9 | Family::O1 | Family::O2 | Family::O3 | Family::O4 => {
            let c = &spec.cols[0];
            Some(format!("SELECT count(*) FROM stage WHERE ({}) IS DISTINCT FROM {}", value_expr(spec.family, c, kind_of(c), k), quote_ident(c)))
        }
        Family::D6 => Some(format!("SELECT count(*) FROM stage WHERE {} IS DISTINCT FROM {}", quote_ident(&spec.cols[0]), quote_ident(&spec.cols[1]))),
        _ => None,
    };
    Built { select, noop_sql }
}

/// The full, ordered list of injection specs for one seed (the preregistered design).
pub fn specs_for_seed(seed: u64) -> Vec<Spec> {
    let mut v = vec![];
    let num: Vec<String> = INJ_NUM.iter().map(|s| s.to_string()).collect();
    let cat: Vec<String> = CATS.iter().map(|s| s.to_string()).collect();
    let mut push = |f: Family, cols: Vec<String>| v.push(Spec { family: f, cols, seed });
    for c in num.iter().chain(cat.iter()).chain([DATE.to_string()].iter()) {
        push(Family::D1, vec![c.clone()]);
    }
    for c in &num { push(Family::D2, vec![c.clone()]); }
    push(Family::D3, vec![DATE.to_string()]);
    for c in &cat { push(Family::D4, vec![c.clone()]); }
    for c in num.iter().chain(cat.iter()) { push(Family::D5, vec![c.clone()]); }
    for (a, b) in SWAP_PAIRS { push(Family::D6, vec![a.to_string(), b.to_string()]); }
    for c in num.iter().chain(cat.iter()).chain([DATE.to_string()].iter()) { push(Family::D7, vec![c.clone()]); }
    for c in &num { push(Family::D8, vec![c.clone()]); }
    for c in &num { push(Family::D9, vec![c.clone()]); }
    for f in [Family::O1, Family::O2, Family::O3, Family::O4] {
        for c in &num { push(f, vec![c.clone()]); }
    }
    v
}

/// Columns of the panel for an injection episode: key + the 9 columns read by Q + targets + CONTEXT_COLUMNS seeded extras.
pub fn panel_columns(spec: &Spec) -> Vec<String> {
    let mut cols: Vec<String> = Q_READ.iter().map(|s| s.to_string()).collect();
    for t in &spec.cols {
        if !cols.contains(t) { cols.push(t.clone()); }
    }
    let mut pool: Vec<String> = all_scored().into_iter().filter(|c| !cols.contains(c)).collect();
    let tag: u64 = spec.cols.iter().flat_map(|c| c.bytes()).fold(spec.seed.wrapping_mul(0x9E37_79B9) ^ (spec.family as u64), |a, b| a.wrapping_mul(131).wrapping_add(b as u64));
    let mut r = dc_gen::Rng::new(tag);
    for _ in 0..CONTEXT_COLUMNS.min(pool.len()) {
        let i = r.range(0, pool.len() as i64) as usize;
        cols.push(pool.remove(i));
    }
    cols
}
