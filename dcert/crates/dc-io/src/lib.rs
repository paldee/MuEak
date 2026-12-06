//! dc-io: DuckDB session, source adapters (CSV / Parquet / DuckDB table), key discovery + validity, witness fetch.
use anyhow::{anyhow, bail, Context, Result};
use dc_core::{quote_ident, Kind, KeyReport};
use duckdb::Connection;
use std::io::Read;

pub const REF: &str = "ref_t";
pub const NEW: &str = "new_t";

#[derive(Clone, Debug)]
pub struct ColInfo {
    pub name: String,
    pub db_type: String,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SourceKind {
    Csv,
    Parquet,
    DuckDb { table: String },
}
#[derive(Clone, Debug)]
pub struct Source {
    pub spec: String,
    pub path: String,
    pub kind: SourceKind,
}
impl Source {
    /// `file.csv`, `file.parquet`, `file.duckdb[:table]` (default table `batch`).
    pub fn parse(spec: &str) -> Result<Source> {
        let (p, tbl) = match spec.rfind(':') {
            Some(i) if (spec[..i].ends_with(".duckdb") || spec[..i].ends_with(".db")) => (&spec[..i], Some(spec[i + 1..].to_string())),
            _ => (spec, None),
        };
        let lower = p.to_ascii_lowercase();
        let kind = if lower.ends_with(".parquet") || lower.ends_with(".pq") {
            SourceKind::Parquet
        } else if lower.ends_with(".csv") || lower.ends_with(".csv.gz") || lower.ends_with(".tsv") {
            SourceKind::Csv
        } else if lower.ends_with(".duckdb") || lower.ends_with(".db") {
            SourceKind::DuckDb { table: tbl.unwrap_or_else(|| "batch".into()) }
        } else {
            bail!("cannot infer source type of '{spec}' (expected .csv, .parquet or .duckdb[:table])")
        };
        Ok(Source { spec: spec.to_string(), path: p.to_string(), kind })
    }
    /// SQL FROM-expression that reads the source from outside the session (used in repair.sql).
    pub fn from_expr(&self) -> String {
        let abs = std::fs::canonicalize(&self.path).map(|p| p.display().to_string()).unwrap_or_else(|_| self.path.clone());
        match &self.kind {
            SourceKind::Csv => format!("read_csv_auto('{}', sample_size=-1)", abs.replace('\'', "''")),
            SourceKind::Parquet => format!("read_parquet('{}')", abs.replace('\'', "''")),
            SourceKind::DuckDb { table } => format!("{}", quote_ident(table)),
        }
    }
}

pub fn file_digest(path: &str) -> Result<String> {
    let mut f = std::fs::File::open(path).with_context(|| format!("open {path}"))?;
    let mut h = blake3::Hasher::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().to_hex().to_string())
}

/// Column values of witness pairs. `num` = exact micro-units (value*1e6 rounded), `txt` = canonical text.
#[derive(Clone, Debug, Default)]
pub struct ColData {
    pub name: String,
    pub kind: Option<Kind>,
    pub num: Vec<Option<i128>>,
    pub txt: Vec<Option<String>>,
}
#[derive(Clone, Debug, Default)]
pub struct Witnesses {
    pub keys: Vec<String>,
    pub r: Vec<ColData>,
    pub n: Vec<ColData>,
}

pub struct Db {
    pub conn: Connection,
}

impl Db {
    pub fn open_mem() -> Result<Db> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA threads=2;")?;
        Ok(Db { conn })
    }
    pub fn exec(&self, sql: &str) -> Result<()> {
        self.conn.execute_batch(sql).with_context(|| format!("SQL failed: {}", sql.chars().take(300).collect::<String>()))
    }
    pub fn scalar_i64(&self, sql: &str) -> Result<i64> {
        Ok(self.conn.query_row(sql, [], |r| r.get::<_, i64>(0)).with_context(|| format!("SQL failed: {sql}"))?)
    }
    pub fn scalar_str(&self, sql: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row(sql, [], |r| r.get::<_, Option<String>>(0)).with_context(|| format!("SQL failed: {sql}"))?)
    }
    /// all rows, every column as Option<String> (caller must CAST to VARCHAR in SQL).
    pub fn rows_str(&self, sql: &str, ncols: usize) -> Result<Vec<Vec<Option<String>>>> {
        let mut st = self.conn.prepare(sql).with_context(|| format!("SQL failed: {sql}"))?;
        let mut rows = st.query([])?;
        let mut out = vec![];
        while let Some(r) = rows.next()? {
            let mut v = Vec::with_capacity(ncols);
            for i in 0..ncols {
                v.push(r.get::<_, Option<String>>(i)?);
            }
            out.push(v);
        }
        Ok(out)
    }

    /// Materialise a source as table `alias`.
    pub fn load(&self, alias: &str, src: &Source) -> Result<()> {
        let sql = match &src.kind {
            SourceKind::Csv => format!("CREATE OR REPLACE TABLE {alias} AS SELECT * FROM read_csv_auto('{}', sample_size=-1)", src.path.replace('\'', "''")),
            SourceKind::Parquet => format!("CREATE OR REPLACE TABLE {alias} AS SELECT * FROM read_parquet('{}')", src.path.replace('\'', "''")),
            SourceKind::DuckDb { table } => {
                let att = format!("att_{alias}");
                self.exec(&format!("ATTACH '{}' AS {att} (READ_ONLY)", src.path.replace('\'', "''")))?;
                format!("CREATE OR REPLACE TABLE {alias} AS SELECT * FROM {att}.{}", quote_ident(table))
            }
        };
        self.exec(&sql)
    }

    pub fn columns(&self, alias: &str) -> Result<Vec<ColInfo>> {
        let rows = self.rows_str(&format!("SELECT column_name, column_type FROM (DESCRIBE {alias})"), 2)?;
        Ok(rows
            .into_iter()
            .map(|r| {
                let t = r[1].clone().unwrap_or_default();
                ColInfo { name: r[0].clone().unwrap_or_default(), kind: Kind::from_duckdb(&t), db_type: t }
            })
            .collect())
    }
    pub fn row_count(&self, alias: &str) -> Result<u64> {
        Ok(self.scalar_i64(&format!("SELECT count(*) FROM {alias}"))? as u64)
    }

    /// Order-insensitive exact digest of a column: (type, row count, sum of 64-bit hashes as HUGEINT).
    pub fn column_digest(&self, alias: &str, col: &ColInfo) -> Result<String> {
        let c = quote_ident(&col.name);
        let s = self.scalar_str(&format!("SELECT CAST(count(*) AS VARCHAR) || ':' || CAST(coalesce(sum(CAST(hash({c}) AS HUGEINT)),0) AS VARCHAR) FROM {alias}"))?;
        Ok(format!("{}:{}", col.db_type, s.unwrap_or_default()))
    }

    fn is_unique_key(&self, alias: &str, col: &str) -> Result<bool> {
        let c = quote_ident(col);
        Ok(self.scalar_i64(&format!("SELECT CAST(count(*) = count(DISTINCT {c}) AND count({c}) = count(*) AND count(*) > 0 AS INTEGER) FROM {alias}"))? == 1)
    }

    /// Candidate keys: same-named columns unique and non-null in both tables, ordered by witness overlap (desc).
    pub fn key_candidates(&self, rc: &[ColInfo], nc: &[ColInfo]) -> Result<Vec<(String, u64)>> {
        let mut out = vec![];
        for c in rc {
            if !nc.iter().any(|n| n.name == c.name) {
                continue;
            }
            if !self.is_unique_key(REF, &c.name)? || !self.is_unique_key(NEW, &c.name)? {
                continue;
            }
            let q = quote_ident(&c.name);
            let ov = self.scalar_i64(&format!("SELECT count(*) FROM {REF} r JOIN {NEW} n ON CAST(r.{q} AS VARCHAR) = CAST(n.{q} AS VARCHAR)"))?;
            if ov > 0 {
                out.push((c.name.clone(), ov as u64));
            }
        }
        out.sort_by(|a, b| b.1.cmp(&a.1));
        Ok(out)
    }

    /// Key validity: unique in both, and on joined rows a strict majority of the other same-named columns agree
    /// (a column "agrees" if >= 50% of joined rows are equal, NULL-safe). Otherwise the key is a reused surrogate.
    pub fn key_validity(&self, key: &str, source: &str, rc: &[ColInfo], nc: &[ColInfo], m_min: u64) -> Result<KeyReport> {
        let mut rep = KeyReport { column: Some(key.to_string()), source: source.to_string(), valid: false, witnesses: 0, column_agreement: vec![], reason: None };
        if !rc.iter().any(|c| c.name == key) || !nc.iter().any(|c| c.name == key) {
            rep.reason = Some(format!("key column '{key}' missing in one of the tables"));
            return Ok(rep);
        }
        if !self.is_unique_key(REF, key)? || !self.is_unique_key(NEW, key)? {
            rep.reason = Some(format!("key '{key}' is not unique and non-null in both tables"));
            return Ok(rep);
        }
        let q = quote_ident(key);
        let m = self.scalar_i64(&format!("SELECT count(*) FROM {REF} r JOIN {NEW} n ON CAST(r.{q} AS VARCHAR) = CAST(n.{q} AS VARCHAR)"))? as u64;
        rep.witnesses = m;
        if m == 0 {
            rep.reason = Some("key has no overlap between the deliveries (no witnesses)".into());
            return Ok(rep);
        }
        let others: Vec<&ColInfo> = rc.iter().filter(|c| c.name != key && nc.iter().any(|n| n.name == c.name)).collect();
        if others.is_empty() {
            rep.reason = Some("no other same-named column to validate the key against".into());
            return Ok(rep);
        }
        let exprs: Vec<String> = others
            .iter()
            .map(|c| {
                let cq = quote_ident(&c.name);
                format!("CAST(avg(CASE WHEN CAST(r.{cq} AS VARCHAR) IS NOT DISTINCT FROM CAST(n.{cq} AS VARCHAR) THEN 1.0 ELSE 0.0 END) AS VARCHAR)")
            })
            .collect();
        let row = self.rows_str(&format!("SELECT {} FROM {REF} r JOIN {NEW} n ON CAST(r.{q} AS VARCHAR) = CAST(n.{q} AS VARCHAR)", exprs.join(", ")), others.len())?;
        let mut agree = 0usize;
        for (c, v) in others.iter().zip(row[0].iter()) {
            let f: f64 = v.as_deref().unwrap_or("0").parse().unwrap_or(0.0);
            if f >= 0.5 {
                agree += 1;
            }
            rep.column_agreement.push((c.name.clone(), f));
        }
        if agree * 2 <= others.len() {
            rep.reason = Some(format!("key validity test failed: only {agree}/{} other columns agree on >=50% of joined rows (reused or unstable surrogate key)", others.len()));
        } else if m < m_min {
            rep.reason = Some(format!("only {m} witnesses (< m_min {m_min})"));
        } else {
            rep.valid = true;
        }
        Ok(rep)
    }

    fn col_exprs(prefix: &str, c: &ColInfo) -> Vec<String> {
        let q = format!("{prefix}.{}", quote_ident(&c.name));
        let num = format!("CASE WHEN isfinite(CAST({q} AS DOUBLE)) THEN CAST(ROUND(CAST({q} AS DOUBLE) * 1000000) AS HUGEINT) END");
        let txt = format!("CAST({q} AS VARCHAR)");
        match c.kind {
            Kind::Num => vec![num],
            Kind::Int => vec![num, txt],
            Kind::Date | Kind::Text => vec![txt],
        }
    }

    /// Fetch all witness pairs (inner join on key) for the given columns. Sorted by key.
    pub fn fetch_witnesses(&self, key: &str, rc: &[ColInfo], nc: &[ColInfo]) -> Result<Witnesses> {
        let q = quote_ident(key);
        let mut sels = vec![format!("CAST(r.{q} AS VARCHAR)")];
        for c in rc {
            sels.extend(Self::col_exprs("r", c));
        }
        for c in nc {
            sels.extend(Self::col_exprs("n", c));
        }
        let sql = format!("SELECT {} FROM {REF} r JOIN {NEW} n ON CAST(r.{q} AS VARCHAR) = CAST(n.{q} AS VARCHAR) ORDER BY 1", sels.join(", "));
        let mut st = self.conn.prepare(&sql).with_context(|| format!("SQL failed: {sql}"))?;
        let mut rows = st.query([])?;
        let mk = |cs: &[ColInfo]| -> Vec<ColData> { cs.iter().map(|c| ColData { name: c.name.clone(), kind: Some(c.kind), ..Default::default() }).collect() };
        let mut w = Witnesses { keys: vec![], r: mk(rc), n: mk(nc) };
        while let Some(row) = rows.next()? {
            w.keys.push(row.get::<_, Option<String>>(0)?.unwrap_or_default());
            let mut i = 1usize;
            for (side, cs) in [(0, rc), (1, nc)] {
                for (ci, c) in cs.iter().enumerate() {
                    let cd = if side == 0 { &mut w.r[ci] } else { &mut w.n[ci] };
                    if c.kind.numeric() {
                        cd.num.push(row.get::<_, Option<i128>>(i)?);
                        i += 1;
                    }
                    if c.kind != Kind::Num {
                        cd.txt.push(row.get::<_, Option<String>>(i)?);
                        i += 1;
                    }
                }
            }
        }
        Ok(w)
    }

    /// Distinct non-null values of a column as text, or None if more than `cap`.
    pub fn domain(&self, alias: &str, col: &str, cap: usize) -> Result<Option<Vec<String>>> {
        let c = quote_ident(col);
        let rows = self.rows_str(&format!("SELECT DISTINCT CAST({c} AS VARCHAR) FROM {alias} WHERE {c} IS NOT NULL LIMIT {}", cap + 1), 1)?;
        if rows.len() > cap {
            return Ok(None);
        }
        Ok(Some(rows.into_iter().filter_map(|r| r[0].clone()).collect()))
    }

    /// Canonical, order-insensitive text of a query result: every cell rendered as text (DOUBLE with 12 significant
    /// digits, DECIMAL/INT exact), rows sorted.
    pub fn canon_query(&self, sql: &str) -> Result<Vec<String>> {
        let sql = sql.trim().trim_end_matches(';');
        let desc = self.rows_str(&format!("SELECT column_name, column_type FROM (DESCRIBE {sql})"), 2)?;
        if desc.is_empty() {
            bail!("query returns no columns");
        }
        let sels: Vec<String> = desc
            .iter()
            .map(|d| {
                let n = quote_ident(d[0].as_deref().unwrap_or(""));
                let t = d[1].as_deref().unwrap_or("").to_ascii_uppercase();
                if t == "DOUBLE" || t == "FLOAT" {
                    format!("coalesce(printf('%.12g', {n}), 'NULL')")
                } else {
                    format!("coalesce(CAST({n} AS VARCHAR), 'NULL')")
                }
            })
            .collect();
        let rows = self.rows_str(&format!("SELECT {} FROM ({sql}) AS _q", sels.join(", ")), desc.len())?;
        let mut v: Vec<String> = rows.into_iter().map(|r| r.into_iter().map(|c| c.unwrap_or_default()).collect::<Vec<_>>().join("\u{1f}")).collect();
        v.sort();
        Ok(v)
    }
}

pub fn err<T>(m: &str) -> Result<T> {
    Err(anyhow!(m.to_string()))
}
