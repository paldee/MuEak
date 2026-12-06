//! dc-gen: E0 retail-orders generator with a real overlap window (witnesses) plus the drift injections.
//! Rust re-implementation of e0/src/{common,gen}.py distributions (streams differ from numpy; see DECISIONS D-01).
use anyhow::Result;
use duckdb::{appender_params_from_iter, types::Value, Connection};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------- RNG (xoshiro256** seeded by splitmix64)
pub struct Rng([u64; 4]);
impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut s = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut next = || {
            s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        Rng([next(), next(), next(), next()])
    }
    pub fn next_u64(&mut self) -> u64 {
        let s = &mut self.0;
        let r = s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        r
    }
    pub fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn range(&mut self, lo: i64, hi_excl: i64) -> i64 {
        lo + (self.next_u64() % (hi_excl - lo) as u64) as i64
    }
    pub fn normal(&mut self) -> f64 {
        let (u1, u2) = (self.f64().max(1e-300), self.f64());
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
    pub fn choice_w(&mut self, w: &[f64]) -> usize {
        let t: f64 = w.iter().sum();
        let mut u = self.f64() * t;
        for (i, x) in w.iter().enumerate() {
            if u < *x {
                return i;
            }
            u -= x;
        }
        w.len() - 1
    }
}

// ---------------------------------------------------------------- tables
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Null,
    I(i64),
    F(f64),
    S(String),
}
#[derive(Clone, Debug)]
pub struct Table {
    /// (name, kind) with kind in "int" | "double" | "text" | "date"
    pub cols: Vec<(String, &'static str)>,
    pub rows: Vec<Vec<Cell>>,
}
impl Table {
    pub fn idx(&self, name: &str) -> usize {
        self.cols.iter().position(|c| c.0 == name).unwrap_or_else(|| panic!("no column {name}"))
    }
    fn map_col(&mut self, name: &str, f: impl Fn(&Cell, &[Cell]) -> Cell) {
        let i = self.idx(name);
        for r in self.rows.iter_mut() {
            let v = f(&r[i], r);
            r[i] = v;
        }
    }
}
fn cents(c: &Cell) -> Option<i64> {
    match c {
        Cell::F(x) => Some((x * 100.0).round() as i64),
        _ => None,
    }
}

pub const N_REF: usize = 60000;
pub const N_OVERLAP: usize = 12000;
const MW: [f64; 12] = [0.9, 0.85, 0.95, 1.0, 1.0, 0.95, 0.9, 0.95, 1.0, 1.05, 1.3, 1.4];

/// Base retail rows (E0 distributions), order_id = id_start..id_start+n.
pub fn gen_rows(seed: u64, n: usize, id_start: i64) -> Table {
    let mut r = Rng::new(seed);
    let coup = ["SAVE10", "SAVE20", "FREESHIP", "VIP5"];
    let mut rows = Vec::with_capacity(n);
    for i in 0..n {
        let m = r.choice_w(&MW) + 1;
        let day = r.range(0, 28) + 1;
        let price = if r.f64() < 0.02 {
            // consume the draw order consistently
            let _ = r.normal();
            Cell::Null
        } else {
            let p = (5.7 + 1.0 * r.normal()).exp().clamp(30.0, 3000.0);
            Cell::F(((p * 100.0).round()) / 100.0)
        };
        let coupon = if r.f64() < 0.6 {
            let _ = r.range(0, 4);
            Cell::Null
        } else {
            Cell::S(coup[r.range(0, 4) as usize].to_string())
        };
        let w = (r.f64() * 45.0 + 5.0 + 0.0) * 10.0;
        let h = (r.f64() * 140.0 + 60.0) * 10.0;
        let wc = if r.f64() < 0.05 { Cell::Null } else { Cell::F(w.round() / 10.0) };
        let hc = if r.f64() < 0.05 { Cell::Null } else { Cell::F(h.round() / 10.0) };
        rows.push(vec![
            Cell::I(id_start + i as i64),
            Cell::S(format!("2025-{:02}-{:02}", m, day)),
            Cell::I(r.range(1, 20001)),
            price,
            Cell::I(r.range(1, 11)),
            Cell::I([1, 2, 3][r.choice_w(&[0.6, 0.3, 0.1])]),
            coupon,
            wc,
            hc,
        ]);
    }
    Table {
        cols: vec![
            ("order_id".into(), "int"),
            ("order_date".into(), "date"),
            ("customer_id".into(), "int"),
            ("price".into(), "double"),
            ("qty".into(), "int"),
            ("status_code".into(), "int"),
            ("coupon_code".into(), "text"),
            ("width".into(), "double"),
            ("height".into(), "double"),
        ],
        rows,
    }
}

// ---------------------------------------------------------------- scenarios
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    D0, D1, D2, D3, D4, D5, D6, D7, D8, D9, H1, H2,
    H1u, O1, O2, O3, O4, RV0, RV1, RV2,
}
impl Scenario {
    pub const ALL12: [Scenario; 12] = [Scenario::D0, Scenario::D1, Scenario::D2, Scenario::D3, Scenario::D4, Scenario::D5, Scenario::D6, Scenario::D7, Scenario::D8, Scenario::D9, Scenario::H1, Scenario::H2];
    pub const EXTRAS: [Scenario; 8] = [Scenario::H1u, Scenario::O1, Scenario::O2, Scenario::O3, Scenario::O4, Scenario::RV0, Scenario::RV1, Scenario::RV2];
    pub fn name(self) -> &'static str {
        match self {
            Scenario::D0 => "D0_clean", Scenario::D1 => "D1_rename", Scenario::D2 => "D2_unit_satang", Scenario::D3 => "D3_ce_to_be",
            Scenario::D4 => "D4_status_remap", Scenario::D5 => "D5_null_sentinel", Scenario::D6 => "D6_swap_wh", Scenario::D7 => "D7_drop_coupon",
            Scenario::D8 => "D8_rename_unit", Scenario::D9 => "D9_gross_to_net", Scenario::H1 => "H1_price_up8", Scenario::H2 => "H2_volume_up30",
            Scenario::H1u => "H1u_price_up8_all", Scenario::O1 => "O1_price_pow1_1", Scenario::O2 => "O2_group_scale", Scenario::O3 => "O3_row_tax",
            Scenario::O4 => "O4_mixed_regime", Scenario::RV0 => "RV0_revisions", Scenario::RV1 => "RV1_revisions_hist", Scenario::RV2 => "RV2_unit_revisions",
        }
    }
    pub fn parse(s: &str) -> Option<Scenario> {
        Self::ALL12.iter().chain(Self::EXTRAS.iter()).copied().find(|x| x.name() == s || x.name().split('_').next() == Some(s))
    }
    /// natural revision rate applied to re-delivered rows in both truth and drifted batch
    pub fn revision_rate(self) -> f64 {
        match self {
            Scenario::RV0 | Scenario::RV1 | Scenario::RV2 => 0.01,
            _ => 0.0,
        }
    }
}

pub struct Pair {
    pub reference: Table,
    /// the new batch without representation drift (truth for the registered report)
    pub truth: Table,
    pub drifted: Table,
}

fn revise(t: &mut Table, seed: u64, rate: f64, n_ref: usize) {
    let mut r = Rng::new(seed ^ 0xDEAD_BEEF);
    let (ip, iq, io) = (t.idx("price"), t.idx("qty"), t.idx("order_id"));
    for row in t.rows.iter_mut() {
        let id = match row[io] { Cell::I(v) => v, _ => 0 };
        if id as usize > n_ref { continue; }
        if r.f64() < rate {
            if let Some(c) = cents(&row[ip]) {
                row[ip] = Cell::F((c + 100 * r.range(1, 21)) as f64 / 100.0);
            }
            if let Cell::I(q) = row[iq] { row[iq] = Cell::I(q % 10 + 1); }
        }
    }
}

/// Build reference, truth and drifted new batch (overlap window = last N_OVERLAP rows of the reference, plus fresh rows).
pub fn make_pair(seed: u64, scen: Scenario) -> Pair {
    make_pair_n(seed, scen, N_REF, N_OVERLAP)
}
pub fn make_pair_n(seed: u64, scen: Scenario, n_ref: usize, overlap: usize) -> Pair {
    let reference = gen_rows(seed, n_ref, 1);
    let mut truth = Table { cols: reference.cols.clone(), rows: reference.rows[n_ref - overlap..].to_vec() };
    let fresh = gen_rows(seed + 1000, n_ref - overlap, n_ref as i64 + 1);
    truth.rows.extend(fresh.rows);
    if scen == Scenario::H2 {
        let extra = gen_rows(seed + 2000, (n_ref as f64 * 0.3) as usize, (2 * n_ref) as i64 + 1);
        truth.rows.extend(extra.rows);
    }
    if scen.revision_rate() > 0.0 {
        revise(&mut truth, seed, scen.revision_rate(), n_ref);
    }
    let mut d = truth.clone();
    let id_of = |row: &[Cell], oi: usize| match row[oi] { Cell::I(v) => v, _ => 0 };
    let oi = d.idx("order_id");
    let fresh_from = n_ref as i64;
    let pi = d.idx("price");
    match scen {
        Scenario::D0 | Scenario::H2 | Scenario::RV0 | Scenario::RV1 => {}
        Scenario::D1 => {
            let vals: Vec<Cell> = d.rows.iter().map(|r| r[pi].clone()).collect();
            for (r, v) in d.rows.iter_mut().zip(vals) { r.push(v); r[pi] = Cell::Null; }
            d.cols.push(("unit_price".into(), "double"));
        }
        Scenario::D2 | Scenario::RV2 => d.map_col("price", |c, _| cents(c).map_or(Cell::Null, |x| Cell::F(x as f64))),
        Scenario::D3 => d.map_col("order_date", |c, _| match c {
            Cell::S(s) => Cell::S(format!("{}{}", s[..4].parse::<i32>().unwrap() + 543, &s[4..])),
            o => o.clone(),
        }),
        Scenario::D4 => {
            d.map_col("status_code", |c, _| match c {
                Cell::I(1) => Cell::S("paid".into()),
                Cell::I(2) => Cell::S("shipped".into()),
                Cell::I(3) => Cell::S("cancelled".into()),
                o => o.clone(),
            });
            let i = d.idx("status_code");
            d.cols[i].1 = "text";
        }
        Scenario::D5 => {
            d.map_col("price", |c, _| if *c == Cell::Null { Cell::F(-1.0) } else { c.clone() });
            d.map_col("coupon_code", |c, _| if *c == Cell::Null { Cell::S("N/A".into()) } else { c.clone() });
            d.map_col("width", |c, _| if *c == Cell::Null { Cell::F(-1.0) } else { c.clone() });
            d.map_col("height", |c, _| if *c == Cell::Null { Cell::F(-1.0) } else { c.clone() });
        }
        Scenario::D6 => {
            let (a, b) = (d.idx("width"), d.idx("height"));
            for r in d.rows.iter_mut() { r.swap(a, b); }
        }
        Scenario::D7 => {
            let i = d.idx("coupon_code");
            d.cols.remove(i);
            for r in d.rows.iter_mut() { r.remove(i); }
        }
        Scenario::D8 => {
            let vals: Vec<Cell> = d.rows.iter().map(|r| cents(&r[pi]).map_or(Cell::Null, |x| Cell::F(x as f64))).collect();
            for (r, v) in d.rows.iter_mut().zip(vals) { r.push(v); r[pi] = Cell::Null; }
            d.cols.push(("unit_price_satang".into(), "double"));
        }
        Scenario::D9 => d.map_col("price", |c, _| cents(c).map_or(Cell::Null, |x| Cell::F(((x * 93 + 50) / 100) as f64 / 100.0))),
        Scenario::H1 => d.map_col("price", |c, r| match (cents(c), id_of(r, oi) > fresh_from) {
            (Some(x), true) => Cell::F(((x * 108 + 50) / 100) as f64 / 100.0),
            _ => c.clone(),
        }),
        Scenario::H1u => d.map_col("price", |c, _| cents(c).map_or(Cell::Null, |x| Cell::F(((x * 108 + 50) / 100) as f64 / 100.0))),
        Scenario::O1 => d.map_col("price", |c, _| match c { Cell::F(p) => Cell::F((p.powf(1.1) * 100.0).round() / 100.0), o => o.clone() }),
        Scenario::O2 => {
            let si = d.idx("status_code");
            d.map_col("price", |c, r| match (cents(c), &r[si]) { (Some(x), Cell::I(3)) => Cell::F(x as f64), _ => c.clone() })
        }
        Scenario::O3 => d.map_col("price", |c, r| {
            let f = [100, 105, 107][(id_of(r, oi) % 3) as usize];
            cents(c).map_or(Cell::Null, |x| Cell::F(((x * f + 50) / 100) as f64 / 100.0))
        }),
        Scenario::O4 => d.map_col("price", |c, r| match (cents(c), id_of(r, oi) > fresh_from) {
            (Some(x), true) => Cell::F(x as f64),
            _ => c.clone(),
        }),
    }
    Pair { reference, truth, drifted: d }
}

// ---------------------------------------------------------------- writers
/// Write a table to .parquet / .csv / .duckdb (table `batch`) by extension.
pub fn write_table(t: &Table, path: &Path) -> Result<()> {
    if let Some(p) = path.parent() { std::fs::create_dir_all(p)?; }
    let conn = Connection::open_in_memory()?;
    let ty = |k: &str, stage: bool| match k { "int" => "BIGINT", "double" => "DOUBLE", "date" => if stage { "VARCHAR" } else { "DATE" }, _ => "VARCHAR" };
    let defs: Vec<String> = t.cols.iter().map(|(n, k)| format!("\"{n}\" {}", ty(k, true))).collect();
    conn.execute_batch(&format!("CREATE TABLE stage ({})", defs.join(", ")))?;
    {
        let mut app = conn.appender("stage")?;
        for r in &t.rows {
            let vals: Vec<Value> = r.iter().map(|c| match c { Cell::Null => Value::Null, Cell::I(i) => Value::BigInt(*i), Cell::F(f) => Value::Double(*f), Cell::S(s) => Value::Text(s.clone()) }).collect();
            app.append_row(appender_params_from_iter(vals))?;
        }
        app.flush()?;
    }
    let sels: Vec<String> = t.cols.iter().map(|(n, k)| if *k == "date" { format!("CAST(\"{n}\" AS DATE) AS \"{n}\"") } else { format!("\"{n}\"") }).collect();
    let ps = path.display().to_string().replace('\'', "''");
    let lower = ps.to_ascii_lowercase();
    if lower.ends_with(".parquet") {
        conn.execute_batch(&format!("COPY (SELECT {} FROM stage) TO '{ps}' (FORMAT PARQUET)", sels.join(", ")))?;
    } else if lower.ends_with(".csv") {
        conn.execute_batch(&format!("COPY (SELECT {} FROM stage) TO '{ps}' (FORMAT CSV, HEADER)", sels.join(", ")))?;
    } else {
        let _ = std::fs::remove_file(path);
        conn.execute_batch(&format!("ATTACH '{ps}' AS o; CREATE TABLE o.batch AS SELECT {} FROM stage; DETACH o", sels.join(", ")))?;
    }
    Ok(())
}

pub struct Paths {
    pub reference: PathBuf,
    pub new: PathBuf,
    pub truth: PathBuf,
}
/// Generate and write one (seed, scenario) episode as Parquet files under `dir`.
pub fn generate(dir: &Path, seed: u64, scen: Scenario) -> Result<Paths> {
    let p = make_pair(seed, scen);
    let base = format!("{}_s{}", scen.name(), seed);
    let paths = Paths { reference: dir.join(format!("{base}_ref.parquet")), new: dir.join(format!("{base}_new.parquet")), truth: dir.join(format!("{base}_truth.parquet")) };
    write_table(&p.reference, &paths.reference)?;
    write_table(&p.drifted, &paths.new)?;
    write_table(&p.truth, &paths.truth)?;
    Ok(paths)
}
