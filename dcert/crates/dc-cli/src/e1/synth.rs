//! Tiny synthetic stand-in for the prepared OpenFoodFacts snapshots (same columns as scripts/e1_prep_off.py): used ONLY by unit tests and
//! `dcert-e1 selftest`, never as evidence. h0 -> a -> b with ~1% natural revisions per step and 10% fresh rows in b.
use super::*;
use anyhow::Result;
use dc_io::Db;
use std::path::{Path, PathBuf};

pub fn write_synth(dir: &Path, n: i64) -> Result<(PathBuf, PathBuf, PathBuf)> {
    std::fs::create_dir_all(dir)?;
    let db = Db::open_mem()?;
    let mut paths = vec![];
    for (snap, name) in ["h0", "a", "b"].iter().enumerate() {
        let rows = if snap == 2 { n + n / 10 } else { n };
        let mut cols = vec!["'c' || CAST(i AS VARCHAR) AS code".to_string(), format!("1700000000 + i + {} * 10 AS last_modified_t", snap), "CAST(DATE '2015-01-01' + CAST(hash(i * 3) % 3000 AS INTEGER) AS DATE) AS created_date".to_string()];
        for (j, c) in NUTRIENTS.iter().enumerate() {
            let rev = if *c == "fat_100g" { format!(" + 1.0 * (CASE WHEN hash(i * 7 + 1) % 100 = 0 AND {snap} >= 1 THEN 1 ELSE 0 END + CASE WHEN hash(i * 7 + 2) % 100 = 0 AND {snap} >= 2 THEN 1 ELSE 0 END)") } else { String::new() };
            cols.push(format!("CASE WHEN hash(i * 100 + {j}) % 10 < 7 THEN round((hash(i * 31 + {j}) % 100000) / 100.0 {rev}, 4) END AS {c}"));
        }
        for (j, c) in COUNTS.iter().enumerate() {
            cols.push(format!("CAST(hash(i * 17 + {j}) % 40 AS BIGINT) AS {c}"));
        }
        cols.push("CASE WHEN hash(i * 5) % 10 < 8 THEN ['a','b','c','d','e'][1 + CAST(hash(i * 5 + 1) % 5 AS INTEGER)] END AS nutriscore_grade".into());
        cols.push("CASE WHEN hash(i * 6) % 10 < 8 THEN CAST(1 + hash(i * 6 + 1) % 4 AS INTEGER) END AS nova_group".into());
        cols.push("CASE WHEN hash(i * 8) % 10 < 7 THEN ['a','b','c','d'][1 + CAST(hash(i * 8 + 1) % 4 AS INTEGER)] END AS environmental_score_grade".into());
        cols.push("CAST(i % 10 AS INTEGER) AS _bucket".into());
        cols.push("CAST(hash(i * 13) % 6 AS INTEGER) AS _grp".into());
        let p = dir.join(format!("synth_{name}.parquet"));
        db.exec(&format!("COPY (SELECT {} FROM range({rows}) t(i)) TO '{}' (FORMAT PARQUET)", cols.join(", "), p.display()))?;
        paths.push(p);
    }
    Ok((paths[1].clone(), paths[2].clone(), paths[0].clone()))
}
