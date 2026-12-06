mod common;
use common::*;
use dc_cli::bench::{write_queries, REPORT_SQL};
use dc_core::Decision;
use dc_engine::{check, Options};
use dc_gen::{make_pair, write_table, Cell, Scenario};

/// D1-like delivery where the old price appears under two new names.
fn two_copies(second_differs_on_fresh_rows: bool, tag: &str) -> (String, String, std::path::PathBuf) {
    let d = tmp(tag);
    let mut p = make_pair(3, Scenario::D1);
    let (ui, oi) = (p.drifted.idx("unit_price"), p.drifted.idx("order_id"));
    p.drifted.cols.push(("unit_price_b".into(), "double"));
    for r in p.drifted.rows.iter_mut() {
        let id = if let Cell::I(i) = r[oi] { i } else { 0 };
        let v = match (&r[ui], second_differs_on_fresh_rows && id > 60000) {
            (Cell::F(x), true) => Cell::F(x * 2.0),
            (c, _) => c.clone(),
        };
        r.push(v);
    }
    let (a, b) = (d.join("a.parquet"), d.join("b.parquet"));
    write_table(&p.reference, &a).unwrap();
    write_table(&p.drifted, &b).unwrap();
    (a.display().to_string(), b.display().to_string(), write_queries(&d).unwrap())
}

#[test]
fn ambiguous_rename_not_q_equivalent_is_quarantined() {
    let (a, b, q) = two_copies(true, "amb1");
    let mut o = Options::new(&a, &b);
    o.queries = Some(q.display().to_string());
    let v = check(&o).unwrap();
    schema_validate(&v);
    assert_eq!(v.batch.decision, Decision::Quarantine, "{:?}", v.batch);
    let c = v.columns.iter().find(|c| c.column == "price").unwrap();
    assert_eq!(c.surviving.len(), 2, "both candidate columns must be listed: {:?}", c);
}

#[test]
fn ambiguous_rename_q_equivalent_is_repaired() {
    let (a, b, q) = two_copies(false, "amb2");
    let mut o = Options::new(&a, &b);
    o.queries = Some(q.display().to_string());
    let v = check(&o).unwrap();
    assert_eq!(v.batch.decision, Decision::Repair, "{:?}", v.batch);
}

#[test]
fn ambiguous_column_not_read_is_uncertified_pass() {
    // the registered query reads neither price nor its copies -> gate passes, column flagged uncertified, never rewritten
    let (a, b, _) = two_copies(true, "amb3");
    let d = tmp("amb3");
    let q = d.join("q_count.sql");
    std::fs::write(&q, "select count(*) from batch;").unwrap();
    let mut o = Options::new(&a, &b);
    o.queries = Some(q.display().to_string());
    let v = check(&o).unwrap();
    assert_eq!(v.batch.decision, Decision::Pass, "{:?}", v.batch);
    assert!(v.batch.uncertified_columns.contains(&"price".to_string()));
    let _ = REPORT_SQL;
}
