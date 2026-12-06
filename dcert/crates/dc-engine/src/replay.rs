//! Repair-view generation and exact query replay (clause v).
use anyhow::Result;
use dc_core::{quote_ident, Kind, Transform};
use dc_io::{ColInfo, Db, NEW, REF};

/// How one reference column is reproduced from the new delivery. `src = None`: the column is gone (NULL-filled).
#[derive(Clone, Debug)]
pub struct ColPlan {
    pub ref_col: ColInfo,
    pub src: Option<(ColInfo, Transform)>,
}

pub fn select_exprs(plans: &[ColPlan]) -> Vec<String> {
    plans
        .iter()
        .map(|p| {
            let e = match &p.src {
                Some((nc, t)) => t.inverse_expr(&nc.name, nc.kind, &p.ref_col.db_type, p.ref_col.kind).unwrap_or_else(|| format!("CAST(NULL AS {})", p.ref_col.db_type)),
                None => format!("CAST(NULL AS {})", p.ref_col.db_type),
            };
            format!("{e} AS {}", quote_ident(&p.ref_col.name))
        })
        .collect()
}

/// Text of the repair view over `from_expr` (the new delivery). New-only columns are passed through.
pub fn view_sql(view: &str, plans: &[ColPlan], new_cols: &[ColInfo], from_expr: &str) -> String {
    let mut sels = select_exprs(plans);
    let ref_names: Vec<&str> = plans.iter().map(|p| p.ref_col.name.as_str()).collect();
    for nc in new_cols {
        if !ref_names.contains(&nc.name.as_str()) {
            let used = plans.iter().any(|p| p.src.as_ref().map(|s| s.0.name == nc.name).unwrap_or(false));
            if !used {
                sels.push(quote_ident(&nc.name));
            }
        }
    }
    format!("CREATE OR REPLACE VIEW {} AS\nSELECT\n  {}\nFROM {from_expr};\n", quote_ident(view), sels.join(",\n  "))
}

fn norm_select(cols: &[ColInfo]) -> String {
    cols.iter()
        .map(|c| {
            let q = quote_ident(&c.name);
            if c.kind == Kind::Num { format!("CAST({q} AS DECIMAL(24,6)) AS {q}") } else { q }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub struct ReplayOut {
    pub equal: bool,
    pub rows: u64,
    pub details: Vec<String>,
    /// canonical result of the repaired side, per query
    pub new_side: Vec<Vec<String>>,
}

/// Run every registered query on (reference witnesses) and (repaired view over the same witnesses); compare exactly.
/// `queries` empty = default contract: all columns, exact (SELECT * as a multiset).
pub fn replay(db: &Db, key: &str, qtable: &str, queries: &[String], plans: &[ColPlan], keys: &[String]) -> Result<ReplayOut> {
    db.exec("CREATE OR REPLACE TABLE wk(k VARCHAR)")?;
    {
        let mut app = db.conn.appender("wk")?;
        for k in keys {
            app.append_row([k.as_str()])?;
        }
        app.flush()?;
    }
    let rcols: Vec<ColInfo> = plans.iter().map(|p| p.ref_col.clone()).collect();
    let kq = quote_ident(key);
    db.exec(&format!("CREATE OR REPLACE TEMP VIEW rside AS SELECT {} FROM (SELECT * FROM {REF} WHERE CAST({kq} AS VARCHAR) IN (SELECT k FROM wk))", norm_select(&rcols)))?;
    db.exec(&format!(
        "CREATE OR REPLACE TEMP VIEW nside AS SELECT {} FROM (SELECT {} FROM {NEW} WHERE CAST({kq} AS VARCHAR) IN (SELECT k FROM wk))",
        norm_select(&rcols),
        select_exprs(plans).join(", ")
    ))?;
    let default_q = format!("SELECT * FROM {}", quote_ident(qtable));
    let qs: Vec<String> = if queries.is_empty() { vec![default_q] } else { queries.to_vec() };
    let mut out = ReplayOut { equal: true, rows: keys.len() as u64, details: vec![], new_side: vec![] };
    for (i, q) in qs.iter().enumerate() {
        db.exec(&format!("CREATE OR REPLACE TEMP VIEW {} AS SELECT * FROM rside", quote_ident(qtable)))?;
        let a = db.canon_query(q)?;
        db.exec(&format!("CREATE OR REPLACE TEMP VIEW {} AS SELECT * FROM nside", quote_ident(qtable)))?;
        let b = db.canon_query(q)?;
        if a != b {
            out.equal = false;
            let diff = a.iter().zip(b.iter()).find(|(x, y)| x != y);
            out.details.push(format!("query #{}: results differ ({} vs {} rows){}", i + 1, a.len(), b.len(), diff.map(|d| format!("; first difference reference='{}' repaired='{}'", d.0.replace('\u{1f}', "|"), d.1.replace('\u{1f}', "|"))).unwrap_or_default()));
        }
        out.new_side.push(b);
    }
    db.exec(&format!("DROP VIEW IF EXISTS {}", quote_ident(qtable)))?;
    Ok(out)
}
