//! dcert-A on SYNTHETIC data only (never evidence): every refusal class, repair, audit and the consistency with the naive arm.
use dc_engine::audit::{audit, AuditCfg};
use dc_engine::dcert_a::*;
use dc_engine::naive::{naive_check, NaiveDecision};
use dc_io::Db;
use std::path::PathBuf;

fn tmp(name: &str) -> PathBuf {
    let p = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("dcert_a_tests").join(name);
    std::fs::create_dir_all(&p).unwrap();
    p
}
const N_OLD: i64 = 600;
const N_NEW: i64 = 750;
fn u(i: &str, seed: i64) -> String {
    format!("CASE WHEN hash({i} * 100 + {seed}) % 10 < 7 THEN round((hash({i} * 31 + {seed}) % 100000) / 100.0 + 1.0, 4) END")
}
fn pair(name: &str, old: &[(&str, String)], new: &[(&str, String)], n_old: i64) -> (String, String) {
    let d = tmp(name);
    let db = Db::open_mem().unwrap();
    let mut out = vec![];
    for (tag, cols, n) in [("old", old, n_old), ("new", new, N_NEW)] {
        let sel: Vec<String> = std::iter::once("'k' || CAST(i AS VARCHAR) AS code".to_string()).chain(cols.iter().map(|(c, e)| format!("{e} AS \"{c}\""))).collect();
        let p = d.join(format!("{tag}.parquet"));
        db.exec(&format!("COPY (SELECT {} FROM range({n}) t(i)) TO '{}' (FORMAT PARQUET)", sel.join(", "), p.display())).unwrap();
        out.push(p.display().to_string());
    }
    (out[0].clone(), out[1].clone())
}
fn same(cols: &[(&str, String)]) -> Vec<(&'static str, String)> {
    cols.iter().map(|(c, e)| (Box::leak(c.to_string().into_boxed_str()) as &'static str, e.clone())).collect()
}
fn base() -> Vec<(&'static str, String)> {
    same(&[
        ("u", u("i", 1)),
        ("v", u("i", 2)),
        ("g", "CASE WHEN hash(i * 5) % 10 < 8 THEN ['a','b','c','d'][1 + CAST(hash(i * 5 + 1) % 4 AS INTEGER)] END".into()),
        ("cnt", "CAST(hash(i * 17) % 40 AS BIGINT) + 20".into()),
    ])
}
fn run(old: &str, new: &str) -> AResult {
    check_a(&AOptions::new(old, new, "code")).unwrap()
}
fn dec(r: &AResult, c: &str) -> (ADecision, Option<Refusal>) {
    let x = r.col(c).unwrap();
    (x.decision, x.class)
}
/// evaluate the repair view over the new file and compare column `c` with the old file on the old keys
fn view_matches_old(r: &AResult, new: &str, old: &str, c: &str) -> bool {
    let db = Db::open_mem().unwrap();
    let sql = r.repair_sql.as_ref().expect("repair view").replace(&format!("read_parquet('{}')", std::fs::canonicalize(new).unwrap().display()), &format!("read_parquet('{new}')"));
    db.exec(&sql).unwrap();
    let q = format!("SELECT count(*) FROM batch__repaired v JOIN read_parquet('{old}') o USING (code) WHERE v.\"{c}\" IS DISTINCT FROM o.\"{c}\"");
    db.scalar_i64(&q).unwrap() == 0
}

#[test]
fn clean_pair_with_small_revisions_passes_everything() {
    let mut new = base();
    new[0].1 = format!("CASE WHEN i % 100 = 3 AND i < {N_OLD} THEN {} + 1.0 ELSE {} END", u("i", 1), u("i", 1)); // ~1% revised
    let (o, n) = pair("clean", &base(), &new, N_OLD);
    let r = run(&o, &n);
    for c in ["u", "v", "g", "cnt"] {
        assert_eq!(dec(&r, c), (ADecision::Pass, None), "{c}: {:?}", r.col(c));
    }
    assert!(r.repair_sql.is_none());
    assert_eq!(r.exit_code(), 0);
}

#[test]
fn scale_is_repaired_exactly_and_agrees_with_naive() {
    let mut new = base();
    new[0].1 = format!("round(({}) * 1000.0, 6)", u("i", 1));
    let (o, n) = pair("scale", &base(), &new, N_OLD);
    let r = run(&o, &n);
    assert_eq!(dec(&r, "u"), (ADecision::Repair, None), "{:?}", r.col("u"));
    assert_eq!(dec(&r, "v").0, ADecision::Pass);
    assert!(view_matches_old(&r, &n, &o, "u"));
    // best_fit_agrees_with_naive
    let nv = naive_check(&o, &n, "code", 0.05).unwrap();
    let nc = nv.columns.iter().find(|c| c.column == "u").unwrap();
    assert_eq!(nc.decision, NaiveDecision::Repair);
    assert_eq!(nc.description, r.col("u").unwrap().description);
    assert_eq!(r.exit_code(), 10);
}

#[test]
fn rename_is_repaired() {
    let mut new = base();
    new[1] = ("v__v2", u("i", 2));
    let (o, n) = pair("rename", &base(), &new, N_OLD);
    let r = run(&o, &n);
    assert_eq!(dec(&r, "v"), (ADecision::Repair, None), "{:?}", r.col("v"));
    assert_eq!(r.col("v").unwrap().src.as_deref(), Some("v__v2"));
    assert!(view_matches_old(&r, &n, &o, "v"));
}

#[test]
fn recode_with_enough_support_is_repaired() {
    let mut new = base();
    new[2].1 = "CASE WHEN hash(i * 5) % 10 < 8 THEN 'x_' || ['a','b','c','d'][1 + CAST(hash(i * 5 + 1) % 4 AS INTEGER)] END".into();
    let (o, n) = pair("recode", &base(), &new, N_OLD);
    let r = run(&o, &n);
    assert_eq!(dec(&r, "g"), (ADecision::Repair, None), "{:?}", r.col("g"));
    assert!(view_matches_old(&r, &n, &o, "g"));
}

#[test]
fn ambiguous_scale_few_nonzero_witnesses() {
    // z: nonzero on 10 witnesses (i < 10) and on all fresh rows; new = old * 1000
    let z = "CASE WHEN i < 10 OR i >= 600 THEN 5.0 + i ELSE 0.0 END";
    let mut old = base();
    old.push(("z", z.into()));
    let mut new = base();
    new.push(("z", format!("round(({z}) * 1000.0, 6)")));
    let (o, n) = pair("amb_scale", &old, &new, N_OLD);
    let r = run(&o, &n);
    assert_eq!(dec(&r, "z"), (ADecision::Refuse, Some(Refusal::AmbiguousScale)), "{:?}", r.col("z"));
    assert!(r.col("z").unwrap().distinguishing.unwrap().0 < 30);
    // the guards arm has no margin test: it repairs when the informative-witness guard passes; here informative = 600 (zeros count), so it repairs
    let g = check_a(&AOptions { mode: Mode::NaiveGuards, ..AOptions::new(&o, &n, "code") }).unwrap();
    assert_eq!(g.col("z").unwrap().decision, ADecision::Repair);
}

#[test]
fn ambiguous_swap_columns_equal_on_most_rows() {
    // p and q agree except on 5 witness rows; the new delivery swaps them; fresh rows differ
    let p = "round(10.0 + (hash(i * 3) % 1000) / 10.0, 4)";
    let q = format!("CASE WHEN i < 5 OR i >= 600 THEN round({p} + 3.0, 4) ELSE {p} END");
    let mut old = base();
    old.push(("p", p.into()));
    old.push(("q", q.clone()));
    let mut new = base();
    new.push(("p", q.clone()));
    new.push(("q", p.into()));
    let (o, n) = pair("amb_swap", &old, &new, N_OLD);
    let r = run(&o, &n);
    assert_eq!(dec(&r, "p"), (ADecision::Refuse, Some(Refusal::AmbiguousSwap)), "{:?}", r.col("p"));
    assert_eq!(dec(&r, "q"), (ADecision::Refuse, Some(Refusal::AmbiguousSwap)), "{:?}", r.col("q"));
    // naive + guards repairs (half) of it without noticing
    let g = check_a(&AOptions { mode: Mode::NaiveGuards, ..AOptions::new(&o, &n, "code") }).unwrap();
    assert_eq!(g.col("p").unwrap().decision, ADecision::Repair);
}

#[test]
fn clean_swap_is_repaired_as_a_unit() {
    let mut old = base();
    old.push(("p", u("i", 7)));
    old.push(("q", u("i", 8)));
    let mut new = base();
    new.push(("p", u("i", 8)));
    new.push(("q", u("i", 7)));
    let (o, n) = pair("swap", &old, &new, N_OLD);
    let r = run(&o, &n);
    assert_eq!(dec(&r, "p"), (ADecision::Repair, None), "{:?}", r.col("p"));
    assert_eq!(dec(&r, "q"), (ADecision::Repair, None));
    assert!(view_matches_old(&r, &n, &o, "p") && view_matches_old(&r, &n, &o, "q"));
}

#[test]
fn few_witnesses_refuses_a_non_identity_repair() {
    let mut new = base();
    new[0].1 = format!("round(({}) * 1000.0, 6)", u("i", 1));
    let (o, n) = pair("few", &base(), &new, 30); // only 30 witness rows, about 21 informative
    let r = run(&o, &n);
    assert_eq!(dec(&r, "u"), (ADecision::Refuse, Some(Refusal::FewWitnesses)), "{:?}", r.col("u"));
}

#[test]
fn non_vocabulary_fit_is_diagnosed_not_applied() {
    let mut new = base();
    new[0].1 = format!("round(({}) * 0.93, 6)", u("i", 1));
    let (o, n) = pair("nonvocab", &base(), &new, N_OLD);
    let r = run(&o, &n);
    assert_eq!(dec(&r, "u"), (ADecision::Refuse, Some(Refusal::NonVocabularyFit)), "{:?}", r.col("u"));
    assert!(r.repair_sql.is_none());
    // the naive arm repairs it (to NULLs): the E0/E1 D9 failure
    let nv = naive_check(&o, &n, "code", 0.05).unwrap();
    assert_eq!(nv.columns.iter().find(|c| c.column == "u").unwrap().decision, NaiveDecision::Repair);
    let g = check_a(&AOptions { mode: Mode::NaiveGuards, ..AOptions::new(&o, &n, "code") }).unwrap();
    assert_eq!(g.col("u").unwrap().class, Some(Refusal::NonVocabularyFit));
}

#[test]
fn mixed_regime_fresh_rows_in_another_regime() {
    let mut new = base();
    new[0].1 = format!("CASE WHEN i >= {N_OLD} THEN round(({}) * 100.0, 6) ELSE {} END", u("i", 1), u("i", 1));
    let (o, n) = pair("mixed", &base(), &new, N_OLD);
    let r = run(&o, &n);
    assert_eq!(dec(&r, "u"), (ADecision::Refuse, Some(Refusal::MixedRegime)), "{:?}", r.col("u"));
    assert_eq!(dec(&r, "v").0, ADecision::Pass);
}

#[test]
fn monotone_counter_with_smaller_fresh_rows_is_not_mixed_regime() {
    // 4% of the witnesses of `cnt` moved up; fresh rows are legitimately small
    let mut new = base();
    new[3].1 = format!("CASE WHEN i >= {N_OLD} THEN CAST(1 AS BIGINT) WHEN i % 25 = 0 THEN CAST(hash(i * 17) % 40 AS BIGINT) + 25 ELSE CAST(hash(i * 17) % 40 AS BIGINT) + 20 END");
    let (o, n) = pair("monotone", &base(), &new, N_OLD);
    let mut opts = AOptions::new(&o, &n, "code");
    opts.params.monotone_min_changed = 10;
    let r = check_a(&opts).unwrap();
    assert_eq!(dec(&r, "cnt"), (ADecision::Pass, None), "{:?}", r.col("cnt"));
    // with the default minimum the column is not recognised as monotone and the fresh rows trip the check
    let r2 = run(&o, &n);
    assert_eq!(dec(&r2, "cnt").1, Some(Refusal::MixedRegime));
}

#[test]
fn heavy_revision_is_explained_not_applied() {
    let mut new = base();
    new[0].1 = format!("CASE WHEN i % 5 = 0 THEN {} + 7.0 ELSE {} END", u("i", 1), u("i", 1)); // ~14% of non-null rows revised
    let (o, n) = pair("heavy", &base(), &new, N_OLD);
    let r = run(&o, &n);
    assert_eq!(dec(&r, "u"), (ADecision::Refuse, Some(Refusal::HeavyRevision)), "{:?}", r.col("u"));
    assert_eq!(dec(&r, "v").0, ADecision::Pass);
}

#[test]
fn audit_finds_undeclared_changes_by_kind() {
    // columns: code, last_modified_t, rev, last_updated_t, a (num), n (int), s (text)
    let d = tmp("audit");
    let db = Db::open_mem().unwrap();
    let mk = |tag: &str, a: &str, n: &str, s: &str, lm: &str, rev: &str, lu: &str| {
        let p = d.join(format!("{tag}.parquet"));
        db.exec(&format!(
            "COPY (SELECT 'k' || CAST(i AS VARCHAR) AS code, {lm} AS last_modified_t, {rev} AS rev, {lu} AS last_updated_t, {a} AS a, {n} AS n, {s} AS s FROM range(1000) t(i)) TO '{}' (FORMAT PARQUET)",
            p.display()
        ))
        .unwrap();
        p.display().to_string()
    };
    let old = mk("old", "CAST(i AS DOUBLE)", "CAST(i % 50 AS BIGINT)", "'x'", "100", "1", "100");
    // i < 20: precision change on a, rev and last_updated_t unchanged (U2); 20..30: recount on n, last_updated_t moved (U1, not U2);
    // 30..40: s NULL back-fill (U2); 40..50: a changed AND last_modified_t moved (declared edit)
    let new = mk(
        "new",
        "CASE WHEN i < 20 THEN CAST(i AS DOUBLE) + 0.0004 WHEN i >= 40 AND i < 50 THEN CAST(i AS DOUBLE) + 1.0 ELSE CAST(i AS DOUBLE) END",
        "CASE WHEN i >= 20 AND i < 30 THEN CAST(i % 50 AS BIGINT) + 5 ELSE CAST(i % 50 AS BIGINT) END",
        "CASE WHEN i >= 30 AND i < 40 THEN CAST(NULL AS VARCHAR) ELSE 'x' END",
        "CASE WHEN i >= 40 AND i < 50 THEN 200 ELSE 100 END",
        "CASE WHEN i >= 40 AND i < 50 THEN 2 ELSE 1 END",
        "CASE WHEN (i >= 20 AND i < 30) OR (i >= 40 AND i < 50) THEN 200 ELSE 100 END",
    );
    let rep = audit(&old, &new, &AuditCfg::off("code")).unwrap();
    assert_eq!(rep.joined, 1000);
    assert_eq!(rep.edited_records, 10);
    assert_eq!(rep.unedited_records, 990);
    assert_eq!(rep.u1_records, 40);
    assert_eq!(rep.u1r_records, 40);
    assert_eq!(rep.u2_records, 30, "the 10 recount records had last_updated_t moved");
    assert_eq!(rep.u1_records_updated_t_moved, 10);
    let f = |c: &str| rep.fields.iter().find(|f| f.column == c).unwrap();
    assert_eq!((f("a").changed, f("a").changed_on_edited, f("a").u1, f("a").u2), (30, 10, 20, 20));
    assert_eq!(f("a").by_kind.get("precision_change"), Some(&20));
    assert_eq!((f("n").u1, f("n").u2), (10, 0));
    assert_eq!(f("n").by_kind.get("recount"), Some(&10));
    assert_eq!(f("s").by_kind.get("null_backfill").is_some(), false, "NULL back-fill is the other direction here: value -> NULL");
    assert_eq!(f("s").by_kind.get("null_out"), Some(&10));
    assert_eq!(rep.u1_cells, 40);
    assert_eq!(rep.cells.len(), 40);
    // metadata columns are never audited as data
    assert!(rep.fields.iter().all(|f| !["rev", "last_modified_t", "last_updated_t", "code"].contains(&f.column.as_str())));
    let md = dc_engine::report::markdown(&check_a(&AOptions::new(&old, &new, "code")).unwrap(), Some(&rep));
    assert!(md.contains("## Audit") && md.contains("precision_change 20"), "{md}");
}

#[test]
fn audit_keeps_usage_statistics_out_of_every_total() {
    // review fix: scans_n moves on 300 unedited records (a counter refresh), the data column `a` on 20; last_updated_t moves on 500 unedited records
    let d = tmp("audit_stat");
    let db = Db::open_mem().unwrap();
    let mk = |tag: &str, a: &str, sc: &str, lu: &str| {
        let p = d.join(format!("{tag}.parquet"));
        db.exec(&format!("COPY (SELECT 'k' || CAST(i AS VARCHAR) AS code, 100 AS last_modified_t, 1 AS rev, {lu} AS last_updated_t, {a} AS a, {sc} AS scans_n FROM range(1000) t(i)) TO '{}' (FORMAT PARQUET)", p.display())).unwrap();
        p.display().to_string()
    };
    let old = mk("old", "CAST(i AS DOUBLE)", "CAST(i AS BIGINT)", "100");
    let new = mk("new", "CASE WHEN i < 20 THEN CAST(i AS DOUBLE) + 0.0004 ELSE CAST(i AS DOUBLE) END", "CASE WHEN i < 300 THEN CAST(i AS BIGINT) + 3 ELSE CAST(i AS BIGINT) END", "CASE WHEN i < 500 THEN 200 ELSE 100 END");
    let rep = audit(&old, &new, &AuditCfg::off("code")).unwrap();
    let f = |c: &str| rep.fields.iter().find(|f| f.column == c).unwrap();
    assert!(f("scans_n").stat && !f("a").stat);
    assert_eq!(f("scans_n").u1, 300, "still counted per field");
    assert_eq!((rep.u1_cells, rep.u1_records, rep.cells.len()), (20, 20, 20), "totals, records and the sample pool exclude the statistics field");
    assert_eq!(rep.by_kind.get("recount"), None);
    assert_eq!(rep.u2_cells, 0, "last_updated_t moved on the 20 changed records");
    assert_eq!((rep.unedited_updated_t_moved, rep.unedited_rev_moved), (500, 0), "base rates over all unedited records");
    assert_eq!(rep.other_clocks_present, vec!["rev".to_string(), "last_updated_t".to_string()]);
}

#[test]
fn no_int64_overflow_on_huge_values() {
    // hunt finding: the naive arm crashed on WEO / OWID columns with large |v| (micro-units overflowed INT64; here old micro-units reach 1e18..1e21, new 1e24, and `same` 1e28; values chosen exactly representable as DOUBLE). Widened to i128: huge identity columns
    // pass, a x1000 drift on a huge column is repaired exactly, and nothing errors.
    let big = "CASE WHEN hash(i * 100 + 5) % 10 < 7 THEN (hash(i * 31 + 5) % 1000 + 1) * 1e9 END";
    let mut old = base();
    old.push(("big", big.into()));
    old.push(("same", "(hash(i * 3) % 1000 + 1) * 1e22".into()));
    let mut new = base();
    new.push(("big", format!("({big}) * 1000.0")));
    new.push(("same", "(hash(i * 3) % 1000 + 1) * 1e22".into()));
    let (o, n) = pair("overflow", &old, &new, N_OLD);
    let nv = naive_check(&o, &n, "code", 0.05).unwrap();
    assert_eq!(nv.columns.iter().find(|c| c.column == "same").unwrap().decision, NaiveDecision::Pass);
    assert_eq!(nv.columns.iter().find(|c| c.column == "big").unwrap().decision, NaiveDecision::Repair);
    let r = run(&o, &n);
    assert_eq!(dec(&r, "same"), (ADecision::Pass, None), "{:?}", r.col("same"));
    assert_eq!(dec(&r, "big"), (ADecision::Repair, None), "{:?}", r.col("big"));
}

#[test]
fn near_constant_target_recode_is_refused_naive_repairs_it() {
    // hunt case ror_types_funder in miniature: `t` changes on 20% of rows (> tau), a constant column `lang` exists; the naive arm recodes t <- lang
    let mut old = base();
    old.push(("t", "['edu','co','fac','gov'][1 + CAST(hash(i * 9) % 4 AS INTEGER)]".into()));
    old.push(("lang", "'no_lang_code'".into()));
    let mut new = base();
    new.push(("t", "CASE WHEN i % 5 = 0 THEN ['edu','co','fac','gov'][1 + CAST(hash(i * 9) % 4 AS INTEGER)] || '; funder' ELSE ['edu','co','fac','gov'][1 + CAST(hash(i * 9) % 4 AS INTEGER)] END".into()));
    new.push(("lang", "'no_lang_code'".into()));
    let (o, n) = pair("nearconst", &old, &new, N_OLD);
    let nv = naive_check(&o, &n, "code", 0.05).unwrap();
    let c = nv.columns.iter().find(|c| c.column == "t").unwrap();
    assert_eq!(c.decision, NaiveDecision::Repair, "naive: {}", c.description);
    assert!(c.description.contains("lang"), "{}", c.description);
    let r = run(&o, &n);
    assert_eq!(dec(&r, "t"), (ADecision::Refuse, Some(Refusal::NearConstantTarget)), "{:?}", r.col("t"));
    assert!(r.repair_sql.is_none());
}

#[test]
fn ror_hunt_extract_regression_fixture() {
    // REAL extract (400 ids, stratified 50% changed) of ROR schema-v2 CSV v1.45.1 -> v1.45.2 from the hunt (hunt/raw/ror, public data, not OFF, not the holdout).
    let fx = concat!(env!("CARGO_MANIFEST_DIR"), "/../dc-cli/tests/fixtures/ror_types_v1.45_extract.csv");
    let db = Db::open_mem().unwrap();
    let d = tmp("ror");
    for (tag, suf) in [("old", "v1.45.1"), ("new", "v1.45.2")] {
        db.exec(&format!(
            "COPY (SELECT id, \"types_{suf}\" AS types, \"ror_display_lang_{suf}\" AS ror_display_lang FROM read_csv_auto('{fx}')) TO '{}' (FORMAT PARQUET)",
            d.join(format!("{tag}.parquet")).display()
        ))
        .unwrap();
    }
    let (o, n) = (d.join("old.parquet").display().to_string(), d.join("new.parquet").display().to_string());
    let nv = naive_check(&o, &n, "id", 0.05).unwrap();
    let c = nv.columns.iter().find(|c| c.column == "types").unwrap();
    assert_eq!(c.decision, NaiveDecision::Repair, "the naive arm repairs types <- ror_display_lang (confirmed wrong repair): {}", c.description);
    let r = check_a(&AOptions::new(&o, &n, "id")).unwrap();
    let t = r.col("types").unwrap();
    assert_eq!((t.decision, t.class), (ADecision::Refuse, Some(Refusal::NearConstantTarget)), "{t:?}");
}
