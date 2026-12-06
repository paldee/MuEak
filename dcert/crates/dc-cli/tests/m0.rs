mod common;
use common::*;
use dc_core::Decision;
use dc_engine::{check, Options};
use dc_gen::{gen_rows, make_pair, write_table, Scenario};

#[test]
fn self_pair_all_pass() {
    let d = tmp("m0_self");
    let t = gen_rows(1, 5000, 1);
    let p = d.join("a.parquet");
    write_table(&t, &p).unwrap();
    let s = p.display().to_string();
    for key in [None, Some("order_id".to_string())] {
        let mut o = Options::new(&s, &s);
        o.key = key;
        let v = check(&o).unwrap();
        schema_validate(&v);
        assert_eq!(v.batch.decision, Decision::Pass, "{:?}", v.batch);
        assert!(v.columns.iter().all(|c| c.decision == Decision::Pass), "{:?}", v.columns.iter().map(|c| (&c.column, c.decision)).collect::<Vec<_>>());
        assert!(v.batch.uncertified_columns.is_empty());
    }
}

#[test]
fn reused_surrogate_key_is_rejected() {
    // E0 seed 11 vs seed 12: both order_id 1..N, unrelated facts -> NOT witnesses
    let d = tmp("m0_surrogate");
    let (a, b) = (d.join("s11.parquet"), d.join("s12.parquet"));
    write_table(&gen_rows(11, 5000, 1), &a).unwrap();
    write_table(&gen_rows(12, 5000, 1), &b).unwrap();
    for key in [Some("order_id".to_string()), None] {
        let mut o = Options::new(&a.display().to_string(), &b.display().to_string());
        o.key = key.clone();
        let v = check(&o).unwrap();
        schema_validate(&v);
        assert!(!v.key.valid, "reused surrogate key must be rejected: {:?}", v.key);
        assert!(v.key.reason.as_deref().unwrap_or("").contains("surrogate"), "{:?}", v.key.reason);
        assert_eq!(v.batch.decision, Decision::Quarantine);
        assert!(v.columns.iter().all(|c| c.decision != Decision::Repair));
    }
}

#[test]
fn csv_parquet_duckdb_agree() {
    let d = tmp("m0_formats");
    let p = make_pair(1, Scenario::D2);
    let mut decisions = vec![];
    for ext in ["parquet", "csv", "duckdb"] {
        let (a, b) = (d.join(format!("a.{ext}")), d.join(format!("b.{ext}")));
        write_table(&p.reference, &a).unwrap();
        write_table(&p.drifted, &b).unwrap();
        let v = check(&Options::new(&a.display().to_string(), &b.display().to_string())).unwrap();
        schema_validate(&v);
        decisions.push((ext, v.batch.decision, v.batch.repaired_columns.clone()));
    }
    for x in &decisions {
        assert_eq!(x.1, Decision::Repair, "{decisions:?}");
        assert_eq!(x.2, vec!["price".to_string()], "{decisions:?}");
    }
}

#[test]
fn cli_exit_codes() {
    let d = tmp("m0_cli");
    let p = make_pair(2, Scenario::D2);
    let (a, b) = (d.join("a.parquet"), d.join("b.parquet"));
    write_table(&p.reference, &a).unwrap();
    write_table(&p.drifted, &b).unwrap();
    let out = d.join("v.json");
    let st = std::process::Command::new(env!("CARGO_BIN_EXE_dcert"))
        .args(["check", "--old", &a.display().to_string(), "--new", &b.display().to_string(), "--key", "order_id", "--out", &out.display().to_string()])
        .status()
        .unwrap();
    assert_eq!(st.code(), Some(10));
    assert!(out.exists() && d.join("repair.sql").exists());
    let st = std::process::Command::new(env!("CARGO_BIN_EXE_dcert")).args(["check", "--old", &a.display().to_string(), "--new", &a.display().to_string(), "--out", &out.display().to_string()]).status().unwrap();
    assert_eq!(st.code(), Some(0));
    let st = std::process::Command::new(env!("CARGO_BIN_EXE_dcert")).args(["check", "--old", "/nonexistent.parquet", "--new", &a.display().to_string(), "--out", &out.display().to_string()]).status().unwrap();
    assert_eq!(st.code(), Some(2));
}
