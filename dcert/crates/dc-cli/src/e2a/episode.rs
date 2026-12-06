//! E2-A episode construction: E1's `build_episode` plus the two frontier operations (witness subsample, extra real revisions).
use crate::e1::inject::{build, Family, Spec};
use crate::e1::{DATE, KEY};
use anyhow::Result;
use dc_core::{quote_ident, Kind};
use dc_io::Db;
use std::path::{Path, PathBuf};

pub use crate::e1::eval::Episode;

#[derive(Clone, Debug, Default)]
pub struct Frontier {
    /// keep only this many witnesses (rows present in both deliveries), chosen by a seeded hash; fresh rows are dropped
    pub m: Option<usize>,
    /// percent of witness rows whose NEW-side truth is replaced by a real revised row of the calibration pair (arbitrary revisions)
    pub amp_pct: u32,
    /// calibration pair (old, new) the revised rows are drawn from; must NOT involve the holdout
    pub pool: Option<(PathBuf, PathBuf)>,
    pub seed: u64,
}

fn sq(p: &Path) -> String {
    p.display().to_string().replace('\'', "''")
}
fn in_list(b: &[i64]) -> String {
    b.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}
fn cols_sql(cols: &[String]) -> String {
    cols.iter().map(|c| quote_ident(c)).collect::<Vec<_>>().join(", ")
}

pub fn build_episode_ex(work: &Path, tag: &str, src_ref: &Path, src_new: &Path, buckets: &[i64], cols: &[String], spec: Option<&Spec>, fr: &Frontier) -> Result<Episode> {
    let dir = work.join("ep").join(tag.replace(['|', '+'], "_"));
    std::fs::create_dir_all(&dir)?;
    let db = Db::open_mem()?;
    let mut all = vec![KEY.to_string()];
    all.extend(cols.iter().cloned());
    let bl = in_list(buckets);
    // D3 only: 29 February rows are excluded (calendar artefact of the injector, as in E1)
    let leap_filter = if matches!(spec.map(|s| s.family), Some(Family::D3)) { format!(" AND NOT (month({d}) = 2 AND day({d}) = 29)", d = quote_ident(DATE)) } else { String::new() };
    db.exec(&format!("CREATE TABLE a AS SELECT {} FROM read_parquet('{}') WHERE _bucket IN ({bl}){leap_filter}", cols_sql(&all), sq(src_ref)))?;
    db.exec(&format!(
        "CREATE TABLE stage AS SELECT {}, _grp, (NOT EXISTS (SELECT 1 FROM a WHERE a.{k} = s.{k})) AS _fresh FROM read_parquet('{}') s WHERE _bucket IN ({bl}){}",
        all.iter().map(|c| format!("s.{}", quote_ident(c))).collect::<Vec<_>>().join(", "),
        sq(src_new),
        leap_filter,
        k = quote_ident(KEY)
    ))?;
    let k = quote_ident(KEY);
    if let Some(m) = fr.m {
        db.exec(&format!(
            "CREATE TABLE keep AS SELECT a.{k} AS {k} FROM a JOIN stage s ON a.{k} = s.{k} ORDER BY hash(a.{k} || '#sub{}') LIMIT {m}",
            fr.seed
        ))?;
        db.exec(&format!("DELETE FROM a WHERE {k} NOT IN (SELECT {k} FROM keep)"))?;
        db.exec(&format!("DELETE FROM stage WHERE {k} NOT IN (SELECT {k} FROM keep)"))?;
    }
    if fr.amp_pct > 0 {
        let (po, pn) = fr.pool.as_ref().expect("amplification needs a calibration pool");
        let data_cols: Vec<&String> = cols.iter().collect();
        let sel: Vec<String> = data_cols.iter().map(|c| format!("n.{}", quote_ident(c))).collect();
        db.exec(&format!(
            "CREATE TABLE pool AS SELECT {}, row_number() OVER (ORDER BY hash(n.{k})) AS _pr FROM read_parquet('{}') n JOIN read_parquet('{}') o ON n.{k} = o.{k} WHERE n.last_modified_t IS DISTINCT FROM o.last_modified_t",
            sel.join(", "),
            sq(pn),
            sq(po)
        ))?;
        let pool_n = db.scalar_i64("SELECT count(*) FROM pool")?.max(1);
        let rep: Vec<String> = data_cols.iter().map(|c| format!("CASE WHEN s._amp THEN p.{q} ELSE s.{q} END AS {q}", q = quote_ident(c))).collect();
        db.exec(&format!(
            "CREATE TABLE stage2 AS SELECT s.{k}, {}, s._grp, s._fresh FROM (SELECT *, (hash({k} || '#amp{seed}') % 100) < {pct} AS _amp, row_number() OVER (ORDER BY hash({k} || '#rn{seed}')) AS _rn FROM stage) s \
             LEFT JOIN pool p ON p._pr = 1 + (s._rn * 7919 + {seed}) % {pool_n}",
            rep.join(", "),
            seed = fr.seed,
            pct = fr.amp_pct
        ))?;
        db.exec("DROP TABLE stage; ALTER TABLE stage2 RENAME TO stage")?;
    }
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
