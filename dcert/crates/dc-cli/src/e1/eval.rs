//! Episode construction and evaluation: build ref / truth / injected-new Parquet from the prepared snapshots, run dcert (+ablations) and the naive
//! explainer, judge repairs against the clean truth through the registered queries Q and a strict full-table comparison.
use super::inject::{build, panel_columns, Family, Spec};
use super::*;
use anyhow::{Context, Result};
use dc_core::{quote_ident, Decision, Kind};
use dc_engine::naive::{naive_check, naive_check_multi, NaiveDecision, NaiveResult};
use dc_engine::pipeline::report_on_view;
use dc_engine::{check_ex, load_history, Ablate, Options};
use dc_io::Db;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Prepared inputs. `a` = reference snapshot, `b` = new snapshot (the real pair), `h0` = earlier snapshot for the calibration pair (h0 -> a).
#[derive(Clone, Debug)]
pub struct Ctx {
    pub work: PathBuf,
    pub a: PathBuf,
    pub b: PathBuf,
    pub h0: PathBuf,
}
fn sq(p: &Path) -> String {
    p.display().to_string().replace('\'', "''")
}
fn in_list(b: &[i64]) -> String {
    b.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}
pub fn null_buckets(seed: u64) -> Vec<i64> {
    let s = (seed as i64 - 1) * NULL_BUCKETS_PER_SEED;
    (s..s + NULL_BUCKETS_PER_SEED).collect()
}
pub fn inj_buckets(seed: u64) -> Vec<i64> {
    let s = (seed as i64 - 1) * NULL_BUCKETS_PER_SEED;
    (s..s + INJ_BUCKETS_PER_SEED).collect()
}

pub struct Episode {
    pub ref_p: PathBuf,
    pub new_p: PathBuf,
    pub truth_p: PathBuf,
    pub cols: Vec<(String, Kind)>,
    pub noop: bool,
    pub rows_ref: i64,
    pub rows_new: i64,
    pub fresh_rows: i64,
}

fn cols_sql(cols: &[String]) -> String {
    cols.iter().map(|c| quote_ident(c)).collect::<Vec<_>>().join(", ")
}

/// Build ref / truth / new Parquet for `buckets`, panel `cols` (key added), optional injection.
pub fn build_episode(ctx: &Ctx, tag: &str, src_ref: &Path, src_new: &Path, buckets: &[i64], cols: &[String], spec: Option<&Spec>) -> Result<Episode> {
    let dir = ctx.work.join("ep").join(tag.replace(['|', '+'], "_"));
    std::fs::create_dir_all(&dir)?;
    let db = Db::open_mem()?;
    let mut all = vec![KEY.to_string()];
    all.extend(cols.iter().cloned());
    let mut bl = in_list(buckets);
    // D3 only: a +543-year shift is not invertible on 29 February (the shifted year is not a leap year), a calendar artefact of the injector, not of the
    // algorithm; those rows are excluded from reference, truth and new for D3 episodes (documented in the prereg, section 3)
    let leap_filter = if matches!(spec.map(|s| s.family), Some(Family::D3)) { format!(" AND NOT (month({d}) = 2 AND day({d}) = 29)", d = quote_ident(DATE)) } else { String::new() };
    bl.push_str("");
    db.exec(&format!("CREATE TABLE a AS SELECT {} FROM read_parquet('{}') WHERE _bucket IN ({bl}){leap_filter}", cols_sql(&all), sq(src_ref)))?;
    db.exec(&format!(
        "CREATE TABLE stage AS SELECT {}, _grp, (NOT EXISTS (SELECT 1 FROM a WHERE a.{k} = s.{k})) AS _fresh FROM read_parquet('{}') s WHERE _bucket IN ({bl}){}",
        all.iter().map(|c| format!("s.{}", quote_ident(c))).collect::<Vec<_>>().join(", "),
        sq(src_new),
        leap_filter,
        k = quote_ident(KEY)
    ))?;
    let infos = db.columns("a")?;
    let kinds: Vec<(String, Kind)> = infos.iter().map(|c| (c.name.clone(), c.kind)).collect();
    let (ref_p, truth_p, new_p) = (dir.join("ref.parquet"), dir.join("truth.parquet"), dir.join("new.parquet"));
    let mut noop = false;
    let select = match spec {
        Some(s) => {
            let b = build(s, &kinds);
            if let Some(sql) = &b.noop_sql {
                noop = db.scalar_i64(sql)? == 0;
            }
            b.select
        }
        None => all.iter().map(|c| quote_ident(c)).collect(),
    };
    let rows_ref = db.row_count("a")? as i64;
    let rows_new = db.row_count("stage")? as i64;
    let fresh_rows = db.scalar_i64("SELECT count(*) FROM stage WHERE _fresh")?;
    db.exec(&format!("COPY (SELECT * FROM a) TO '{}' (FORMAT PARQUET)", sq(&ref_p)))?;
    db.exec(&format!("COPY (SELECT {} FROM stage) TO '{}' (FORMAT PARQUET)", cols_sql(&all), sq(&truth_p)))?;
    db.exec(&format!("COPY (SELECT {} FROM stage) TO '{}' (FORMAT PARQUET)", select.join(", "), sq(&new_p)))?;
    Ok(Episode { ref_p, new_p, truth_p, cols: kinds, noop, rows_ref, rows_new, fresh_rows })
}

pub fn queries() -> Vec<String> {
    Q_SQL.split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}
fn queries_star() -> Vec<String> {
    let mut q = queries();
    q.push("SELECT * FROM batch".into());
    q
}

fn parse_cells(r: &str) -> Vec<&str> {
    r.split('\u{1f}').collect()
}
/// max relative difference between two canonical query results (INFINITY on shape / non-numeric difference)
pub fn max_rel_diff(a: &[Vec<String>], b: &[Vec<String>]) -> f64 {
    if a.len() != b.len() {
        return f64::INFINITY;
    }
    let mut worst = 0.0f64;
    for (qa, qb) in a.iter().zip(b) {
        if qa.len() != qb.len() {
            return f64::INFINITY;
        }
        for (ra, rb) in qa.iter().zip(qb) {
            let (ca, cb) = (parse_cells(ra), parse_cells(rb));
            if ca.len() != cb.len() {
                return f64::INFINITY;
            }
            for (x, y) in ca.iter().zip(&cb) {
                if x == y {
                    continue;
                }
                match (x.parse::<f64>(), y.parse::<f64>()) {
                    (Ok(p), Ok(q)) => worst = worst.max((p - q).abs() / q.abs().max(1e-9)),
                    _ => return f64::INFINITY,
                }
            }
        }
    }
    worst
}

pub struct Truth {
    pub q_truth: Vec<Vec<String>>,
    pub tbl_truth: Vec<String>,
    pub delivered_err: bool,
    /// max relative difference of the registered queries run on the DELIVERED (unrepaired) new vs truth; INFINITY if shapes differ
    pub delivered_rel: f64,
}
fn run_on_file(db: &Db, view: &str, path: &Path) -> Result<Vec<Vec<String>>> {
    report_on_view(db, &format!("CREATE OR REPLACE VIEW {view} AS SELECT * FROM read_parquet('{}');", sq(path)), view, "batch", &queries_star())
}
pub fn compute_truth(ep: &Episode) -> Result<Truth> {
    let db = Db::open_mem()?;
    let mut t = run_on_file(&db, "truthv", &ep.truth_p)?;
    let tbl = t.pop().unwrap();
    let (delivered_err, delivered_rel) = match run_on_file(&db, "rawnew", &ep.new_p) {
        Ok(mut d) => {
            d.pop();
            (false, max_rel_diff(&d, &t))
        }
        Err(_) => (true, f64::INFINITY),
    };
    Ok(Truth { q_truth: t, tbl_truth: tbl, delivered_err, delivered_rel })
}
/// (q_equal, table_equal) of a repair view against the truth
pub fn judge(truth: &Truth, view_sql: &Option<String>) -> Result<(Option<bool>, Option<bool>)> {
    let Some(sql) = view_sql else { return Ok((None, None)) };
    let db = Db::open_mem()?;
    match report_on_view(&db, sql, "batch__repaired", "batch", &queries_star()) {
        Ok(mut r) => {
            let tbl = r.pop().unwrap();
            Ok((Some(r == truth.q_truth), Some(tbl == truth.tbl_truth)))
        }
        // a repair view that does not even evaluate is a wrong repair
        Err(_) => Ok((Some(false), Some(false))),
    }
}

fn combine(decs: &[&str]) -> String {
    if decs.iter().all(|d| *d == "REPAIR") {
        "REPAIR".into()
    } else if decs.iter().any(|d| *d == "QUARANTINE" || *d == "ALERT") {
        "QUARANTINE".into()
    } else {
        "PASS".into()
    }
}
fn dec_str(d: Decision) -> &'static str {
    match d {
        Decision::Pass => "PASS",
        Decision::Repair => "REPAIR",
        Decision::Quarantine => "QUARANTINE",
    }
}

fn base_options(ep: &Episode, with_q: bool, qfile: &Path, hist: Option<&Path>, abl: Ablate) -> Options {
    let mut o = Options::new(&ep.ref_p.display().to_string(), &ep.new_p.display().to_string());
    o.key = Some(KEY.into());
    o.m_min = M_MIN;
    if with_q {
        o.queries = Some(qfile.display().to_string());
    }
    o.history = hist.map(|h| h.display().to_string());
    o.ablate = abl;
    o
}
pub fn write_q(work: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(work)?;
    let p = work.join("q_e1.sql");
    if std::fs::read_to_string(&p).ok().as_deref() != Some(Q_SQL) {
        std::fs::write(&p, Q_SQL)?;
    }
    Ok(p)
}

/// Calibration history for a seed: rho+ per column from the pair (h0 -> a) on the seed's null buckets, written once as {"rho_plus": {...}}.
pub fn ensure_history(ctx: &Ctx, seed: u64) -> Result<PathBuf> {
    let p = ctx.work.join(format!("hist_rho_s{seed}.json"));
    if p.exists() {
        return Ok(p);
    }
    let ep = build_episode(ctx, &format!("hist_s{seed}"), &ctx.h0, &ctx.a, &null_buckets(seed), &all_scored(), None)?;
    let list = ctx.work.join(format!("hist_list_s{seed}.json"));
    // DEVIATION E1-D1 (2026-11-19): absolute paths, because load_history resolves relative entries against the list file's directory (path doubled under a relative work dir)
    let (abs_ref, abs_new) = (std::fs::canonicalize(&ep.ref_p)?, std::fs::canonicalize(&ep.new_p)?);
    std::fs::write(&list, serde_json::to_string(&json!([{"old": abs_ref.display().to_string(), "new": abs_new.display().to_string(), "key": KEY}]))?)?;
    let rho = load_history(&list.display().to_string())?;
    let m: serde_json::Map<String, Value> = rho.into_iter().map(|(k, v)| (k, json!(v))).collect();
    std::fs::write(&p, serde_json::to_string_pretty(&json!({"rho_plus": m, "calibration": "h0 -> a, null buckets of the seed"}))?)?;
    Ok(p)
}

fn dcert_json(ep: &Episode, truth: &Truth, targets: &[String], o: &Options) -> Result<Value> {
    let t0 = Instant::now();
    let (v, eval_view) = check_ex(o)?;
    let (qe, te) = judge(truth, &eval_view)?;
    let col = |n: &str| v.columns.iter().find(|c| c.column == n);
    let tdecs: Vec<&str> = targets.iter().map(|t| col(t).map(|c| dec_str(c.decision)).unwrap_or("PASS")).collect();
    let target_read = targets.iter().any(|t| col(t).map(|c| c.read_by_queries).unwrap_or(false));
    let untouched = |d: Decision| -> Vec<String> { v.columns.iter().filter(|c| !targets.contains(&c.column) && c.decision == d).map(|c| c.column.clone()).collect() };
    let surviving: usize = targets.iter().filter_map(|t| col(t)).map(|c| c.surviving.len()).max().unwrap_or(0);
    let diag: Vec<String> = targets.iter().filter_map(|t| col(t)).map(|c| c.repair.as_ref().map(|r| r.description.clone()).or(c.reason.clone()).unwrap_or_default()).collect();
    let _ = ep;
    // per-target evidence (descriptive; lets the report stratify by the calibrated envelope rho+)
    let tstats: Vec<Value> = targets.iter().filter_map(|t| col(t)).map(|c| json!({"c": c.column, "m": c.m_witness, "inf": c.m_informative, "conf": c.conflicts, "rho": c.rho_plus})).collect();
    Ok(json!({
        "batch": dec_str(v.batch.decision), "target": combine(&tdecs), "target_read": target_read, "target_stats": tstats,
        "repaired_untouched": untouched(Decision::Repair), "quarantined_untouched": untouched(Decision::Quarantine),
        "q_equal": qe, "table_equal": te, "surviving": surviving, "diag": diag, "secs": t0.elapsed().as_secs_f64(),
        "surviving_desc": targets.iter().filter_map(|t| col(t)).flat_map(|c| c.surviving.iter().map(|h| h.description.clone())).collect::<Vec<_>>(),
    }))
}

pub const NAIVE_ARMS: [(&str, f64); 2] = [("naive", NAIVE_TAU), ("naive_t01", NAIVE_TAU_SENS)];
fn naive_all(ep: &Episode) -> Result<(Vec<NaiveResult>, f64)> {
    let t0 = Instant::now();
    let r = naive_check_multi(&ep.ref_p.display().to_string(), &ep.new_p.display().to_string(), KEY, &NAIVE_ARMS.map(|a| a.1))?;
    Ok((r, t0.elapsed().as_secs_f64()))
}
fn naive_json(r: &NaiveResult, fit_secs: f64, truth: &Truth, targets: &[String]) -> Result<Value> {
    let (qe, te) = judge(truth, &r.repair_sql)?;
    let ds = |d: &NaiveDecision| match d { NaiveDecision::Pass => "PASS", NaiveDecision::Repair => "REPAIR", NaiveDecision::Alert => "ALERT" };
    let col = |n: &str| r.columns.iter().find(|c| c.column == n);
    let tdecs: Vec<&str> = targets.iter().map(|t| col(t).map(|c| ds(&c.decision)).unwrap_or("PASS")).collect();
    let others = |d: NaiveDecision| -> Vec<String> { r.columns.iter().filter(|c| !targets.contains(&c.column) && c.decision == d).map(|c| c.column.clone()).collect() };
    Ok(json!({
        "target": combine(&tdecs), "repaired_untouched": others(NaiveDecision::Repair), "quarantined_untouched": others(NaiveDecision::Alert),
        "q_equal": qe, "table_equal": te, "diag": targets.iter().filter_map(|t| col(t)).map(|c| c.description.clone()).collect::<Vec<_>>(),
        "secs": fit_secs,
    }))
}

pub const ABL_NAMES: [&str; 4] = ["no_envelope", "no_coverage", "no_uniqueness", "no_replay"];
pub fn ablate_of(name: &str) -> Ablate {
    let mut a = Ablate::default();
    match name {
        "no_envelope" => a.no_envelope = true,
        "no_coverage" => a.no_coverage = true,
        "no_uniqueness" => a.no_uniqueness = true,
        "no_replay" => a.no_replay = true,
        _ => {}
    }
    a
}

/// One injection episode: dcert (full contract, history envelope, registered Q) and the naive explainer; optionally the four ablations.
pub fn run_inj(ctx: &Ctx, spec: &Spec, ablations: bool, primary: bool) -> Result<Value> {
    run_inj_ex(ctx, spec, ablations, primary, false)
}
/// `full` = full-width arm: the panel is all 33 scored columns (every confusable column is present), kind `inj_full`.
pub fn run_inj_ex(ctx: &Ctx, spec: &Spec, ablations: bool, primary: bool, full: bool) -> Result<Value> {
    // record id: primary, ablation and full-width records of the same episode are distinct lines (kind inj / inj_abl / inj_full)
    let cols = if full { all_scored() } else { panel_columns(spec) };
    let ep = build_episode(ctx, &format!("{}{}", if full { "full_" } else if !primary { "abl_" } else { "" }, spec.id()), &ctx.a, &ctx.b, &inj_buckets(spec.seed), &cols, Some(spec))?;
    let mut rec = json!({
        "kind": if full { "inj_full" } else if primary { "inj" } else { "inj_abl" }, "id": spec.id(), "family": spec.family.name(), "cols": spec.cols, "seed": spec.seed,
        "in_algebra": spec.family.in_algebra(), "refusal": spec.family.refusal(), "oa": spec.family.out_of_algebra(),
        "noop": ep.noop, "rows_ref": ep.rows_ref, "rows_new": ep.rows_new, "fresh_rows": ep.fresh_rows, "panel_cols": ep.cols.iter().map(|c| c.0.clone()).collect::<Vec<_>>(),
    });
    if ep.noop {
        return Ok(rec);
    }
    let truth = compute_truth(&ep)?;
    rec["delivered_err"] = json!(truth.delivered_err);
    rec["delivered_rel"] = if truth.delivered_rel.is_finite() { json!(truth.delivered_rel) } else { json!(null) };
    rec["delivered_rel_inf"] = json!(!truth.delivered_rel.is_finite());
    let qf = write_q(&ctx.work)?;
    let hist = ensure_history(ctx, spec.seed)?;
    if primary {
        rec["dcert"] = dcert_json(&ep, &truth, &spec.cols, &base_options(&ep, true, &qf, Some(&hist), Ablate::default()))?;
        let (nv, secs) = naive_all(&ep)?; // one fit shared by both tau arms
        for (i, (name, _)) in NAIVE_ARMS.iter().enumerate() {
            rec[*name] = naive_json(&nv[i], secs, &truth, &spec.cols)?;
        }
    }
    if ablations {
        let mut m = serde_json::Map::new();
        for n in ABL_NAMES {
            m.insert(n.into(), dcert_json(&ep, &truth, &spec.cols, &base_options(&ep, true, &qf, Some(&hist), ablate_of(n)))?);
        }
        rec["ablate"] = Value::Object(m);
    }
    let _ = std::fs::remove_dir_all(ep.ref_p.parent().unwrap());
    Ok(rec)
}

fn col_rows(v: &dc_core::Verdict) -> Vec<Value> {
    v.columns
        .iter()
        .map(|c| json!({"c": c.column, "d": dec_str(c.decision), "read": c.read_by_queries, "m": c.m_witness, "inf": c.m_informative, "conf": c.conflicts, "rho": c.rho_plus, "flags": c.flags, "tier": c.evidence_tier,
            "hyp": c.repair.as_ref().map(|r| r.description.clone())}))
        .collect()
}

/// Real pair, nothing injected (null episode). Modes: registered Q and strict ALL; ablations and naive on the ALL/Q pair; self-pair control for seed 1.
pub fn run_null(ctx: &Ctx, seed: u64) -> Result<Value> {
    let cols = all_scored();
    let ep = build_episode(ctx, &format!("null_s{seed}"), &ctx.a, &ctx.b, &null_buckets(seed), &cols, None)?;
    let truth = compute_truth(&ep)?;
    let qf = write_q(&ctx.work)?;
    let hist = ensure_history(ctx, seed)?;
    let mut rec = json!({"kind": "null", "id": format!("null|s{seed}"), "seed": seed, "rows_ref": ep.rows_ref, "rows_new": ep.rows_new, "fresh_rows": ep.fresh_rows});
    // natural revision descriptives (not outcomes of the method): share of witnesses whose last_modified_t differs between the snapshots
    let db = Db::open_mem()?;
    let bl = in_list(&null_buckets(seed));
    let touched = db.rows_str(
        &format!(
            "SELECT CAST(count(*) AS VARCHAR), CAST(sum(CASE WHEN a.last_modified_t IS DISTINCT FROM b.last_modified_t THEN 1 ELSE 0 END) AS VARCHAR) FROM read_parquet('{}') a JOIN read_parquet('{}') b USING (code) WHERE a._bucket IN ({bl})",
            sq(&ctx.a), sq(&ctx.b)
        ),
        2,
    )?;
    rec["witnesses_joined"] = json!(touched[0][0]);
    rec["witnesses_touched"] = json!(touched[0][1]);
    for (name, with_q, abl) in [("dcert_q", true, Ablate::default()), ("dcert_all", false, Ablate::default())] {
        let t0 = Instant::now();
        let (v, view) = check_ex(&base_options(&ep, with_q, &qf, Some(&hist), abl))?;
        let (qe, te) = judge(&truth, &view)?;
        rec[name] = json!({"batch": dec_str(v.batch.decision), "cols": col_rows(&v), "q_equal": qe, "table_equal": te, "secs": t0.elapsed().as_secs_f64()});
    }
    let mut m = serde_json::Map::new();
    for n in ABL_NAMES {
        let (v, view) = check_ex(&base_options(&ep, false, &qf, Some(&hist), ablate_of(n)))?;
        let (qe, te) = judge(&truth, &view)?;
        m.insert(n.into(), json!({"batch": dec_str(v.batch.decision), "cols": col_rows(&v), "q_equal": qe, "table_equal": te}));
    }
    rec["ablate_all"] = Value::Object(m);
    let (nv, _) = naive_all(&ep)?;
    for (i, (name, _)) in NAIVE_ARMS.iter().enumerate() {
        let r = &nv[i];
        let (qe, te) = judge(&truth, &r.repair_sql)?;
        rec[name] = json!({"cols": r.columns.iter().map(|c| json!({"c": c.column, "d": format!("{:?}", c.decision).to_uppercase(), "rate": c.conflict_rate, "diag": c.description})).collect::<Vec<_>>(), "q_equal": qe, "table_equal": te});
    }
    if seed == 1 {
        let sp = build_episode(ctx, "self_s1", &ctx.a, &ctx.a, &null_buckets(1), &cols, None)?;
        let (v, _) = check_ex(&base_options(&sp, false, &qf, None, Ablate::default()))?;
        rec["self_pair"] = json!({"batch": dec_str(v.batch.decision), "cols": col_rows(&v)});
    }
    let _ = std::fs::remove_dir_all(ep.ref_p.parent().unwrap());
    Ok(rec)
}

/// Median of quantile ratios (unpaired QQ fit) of a numeric column between two files.
pub fn qq_scale(old: &Path, new: &Path, col: &str) -> Result<f64> {
    let db = Db::open_mem()?;
    let c = quote_ident(col);
    let grid = "[0.05,0.1,0.15,0.2,0.25,0.3,0.35,0.4,0.45,0.5,0.55,0.6,0.65,0.7,0.75,0.8,0.85,0.9,0.95]";
    let q = |p: &Path| -> Result<Vec<f64>> {
        let r = db.rows_str(&format!("SELECT CAST(unnest(quantile_cont(CAST({c} AS DOUBLE), {grid})) AS VARCHAR) FROM read_parquet('{}')", sq(p)), 1)?;
        Ok(r.into_iter().filter_map(|x| x[0].as_ref().and_then(|s| s.parse().ok())).collect())
    };
    let (a, b) = (q(old)?, q(new)?);
    let mut ratios: Vec<f64> = a.iter().zip(&b).filter(|(x, _)| **x != 0.0).map(|(x, y)| y / x).collect();
    ratios.sort_by(|x, y| x.partial_cmp(y).unwrap());
    Ok(ratios.get(ratios.len() / 2).copied().context("no quantile ratio")?)
}

/// E0 (retail feed with overlap window): the 12 core scenarios, mode REPORT, dcert vs intended decision; naive explainer on the same episodes; QQ control inputs.
pub fn run_e0(work: &Path, seed: u64, scen: dc_gen::Scenario) -> Result<Value> {
    let dir = work.join("e0");
    let (r, _) = dc_cli_bench::run_episode(&dir, seed, scen, dc_cli_bench::Mode::Report)?;
    let p = dc_gen::generate(&dir, seed, scen)?;
    let nv = naive_check(&p.reference.display().to_string(), &p.new.display().to_string(), "order_id", NAIVE_TAU)?;
    let db = Db::open_mem()?;
    let qs = vec![crate::bench::REPORT_SQL.trim().trim_end_matches(';').to_string(), "SELECT * FROM batch".to_string()];
    let truth = report_on_view(&db, &format!("CREATE OR REPLACE VIEW truthv AS SELECT * FROM read_parquet('{}');", sq(&p.truth)), "truthv", "batch", &qs)?;
    let naive_wrong = match &nv.repair_sql {
        Some(sql) => match report_on_view(&db, sql, "batch__repaired", "batch", &qs) {
            Ok(rep) => rep[0] != truth[0],
            Err(_) => true,
        },
        None => false,
    };
    let naive_repaired = nv.columns.iter().filter(|c| c.decision == NaiveDecision::Repair).map(|c| c.column.clone()).collect::<Vec<_>>();
    let mut rec = json!({"kind": "e0", "id": format!("e0|{}|s{seed}", scen.name()), "scenario": scen.name(), "seed": seed, "expected": format!("{:?}", r.expected), "got": format!("{:?}", r.got), "ok": r.ok, "wrong_repair": r.wrong_repair,
        "naive_repaired": naive_repaired, "naive_wrong_repair": naive_wrong, "naive_alerts": nv.columns.iter().filter(|c| c.decision == NaiveDecision::Alert).count()});
    if matches!(scen, dc_gen::Scenario::D9 | dc_gen::Scenario::H1) {
        let c = qq_scale(&p.reference, &p.new, "price")?;
        rec["qq_scale"] = json!(c);
        rec["qq_flag"] = json!(c.ln().abs() > QQ_FLAG_LOG);
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(rec)
}
use crate::bench as dc_cli_bench;

pub fn family_of(name: &str) -> Option<Family> {
    Family::ALL.iter().copied().find(|f| f.name() == name)
}
