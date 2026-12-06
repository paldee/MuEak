//! Closed-form fitting of hypotheses on paired witnesses + exact conflict counting (tier A).
//! The fits (median ratio, Theil-Sen, contingency table, mode of sentinel) are prior art (Affidavit, Explain-Da-V, TDE); see README.
use dc_core::{micro_to_str, Core, Kind, Transform, SCALE_VOCAB, YEAR_VOCAB};
use dc_io::ColData;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct Cand {
    pub new_idx: usize,
    pub new_name: String,
    pub t: Transform,
    pub m_all: u64,
    pub conf_all: u64,
    pub m_held: u64,
    pub conf_held: u64,
    /// per witness row: true = conflict
    pub mask: Vec<bool>,
    /// None = complete; Some(reason) = coverage problem specific to this candidate (recode/sentinel)
    pub incomplete: Option<String>,
}

pub struct XStats {
    pub informative: u64,
    pub distinct_nonzero: usize,
    pub null_rows: u64,
}

pub fn count_masks(mask: &[bool]) -> (u64, u64, u64, u64) {
    // (m_all, conf_all, m_held (odd rows), conf_held)
    let m_all = mask.len() as u64;
    let conf_all = mask.iter().filter(|b| **b).count() as u64;
    let m_held = mask.iter().enumerate().filter(|(i, _)| i % 2 == 1).count() as u64;
    let conf_held = mask.iter().enumerate().filter(|(i, b)| i % 2 == 1 && **b).count() as u64;
    (m_all, conf_all, m_held, conf_held)
}

pub fn xstats_num(x: &[Option<i128>]) -> XStats {
    let mut set = HashSet::new();
    let (mut inf, mut nul) = (0, 0);
    for v in x {
        match v {
            Some(v) => {
                inf += 1;
                if *v != 0 {
                    set.insert(*v);
                }
            }
            None => nul += 1,
        }
    }
    XStats { informative: inf, distinct_nonzero: set.len(), null_rows: nul }
}
pub fn xstats_txt(x: &[Option<String>]) -> XStats {
    let mut set = HashSet::new();
    let (mut inf, mut nul) = (0, 0);
    for v in x {
        match v {
            Some(v) => {
                inf += 1;
                set.insert(v.clone());
            }
            None => nul += 1,
        }
    }
    XStats { informative: inf, distinct_nonzero: set.len(), null_rows: nul }
}

fn sat(v: i128) -> i64 {
    v.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}
fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

fn mode_i64(v: impl Iterator<Item = i128>) -> Option<i128> {
    let mut h: HashMap<i128, u64> = HashMap::new();
    for x in v {
        *h.entry(x).or_default() += 1;
    }
    h.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))).map(|x| x.0)
}
fn mode_str<'a>(v: impl Iterator<Item = &'a String>) -> Option<String> {
    let mut h: HashMap<&String, u64> = HashMap::new();
    for x in v {
        *h.entry(x).or_default() += 1;
    }
    h.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0))).map(|x| x.0.clone())
}

/// conflict mask for a numeric affine candidate  y = x*num/den + off  (+ sentinel for NULL)
fn num_mask(x: &[Option<i128>], y: &[Option<i128>], num: i128, den: i128, off: i128, tol: i128, null_to: Option<i128>) -> Vec<bool> {
    x.iter()
        .zip(y)
        .map(|(x, y)| match (x, y) {
            (None, None) => null_to.is_some(),
            (None, Some(yv)) => null_to != Some(*yv),
            (Some(_), None) => true,
            (Some(xv), Some(yv)) => {
                let lhs = *yv as i128 * den;
                let rhs = *xv as i128 * num + off * den;
                (lhs - rhs).abs() > tol * den
            }
        })
        .collect()
}

fn quantum_micro(y: &[Option<i128>]) -> i128 {
    let mut q: i128 = 1_000_000;
    while q > 1 && y.iter().flatten().any(|v| v % q != 0) {
        q /= 10;
    }
    q
}

fn median_f(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Some(v[v.len() / 2])
}

fn is_pow10_ratio(num: i128, den: i128) -> bool {
    let g = gcd(num, den).max(1);
    let (n, d) = (num / g, den / g);
    let p = |mut v: i128| {
        while v % 10 == 0 {
            v /= 10;
        }
        v == 1
    };
    (d == 1 && p(n)) || (n == 1 && p(d))
}

/// All numeric candidates for (a -> b). Vocabulary members + sentinel variants + diagnostic affine fits.
pub fn numeric_cands(x: &[Option<i128>], y: &[Option<i128>], new_idx: usize, new_name: &str) -> Vec<Cand> {
    let n = x.len();
    let fit: Vec<usize> = (0..n).step_by(2).collect();
    // sentinel candidate from the fit half: old NULL, new non-null
    let sentinel = mode_i64(fit.iter().filter_map(|&i| if x[i].is_none() { y[i] } else { None }));
    let mut out = vec![];
    let push = |t: Transform, mask: Vec<bool>, out: &mut Vec<Cand>| {
        let (m_all, conf_all, m_held, conf_held) = count_masks(&mask);
        out.push(Cand { new_idx, new_name: new_name.to_string(), t, m_all, conf_all, m_held, conf_held, mask, incomplete: None });
    };
    for k in SCALE_VOCAB {
        let (num, den) = if k >= 0 { (10i128.pow(k as u32), 1) } else { (1, 10i128.pow((-k) as u32)) };
        let core = if k == 0 { Core::Identity } else { Core::Scale { k } };
        push(Transform { core: core.clone(), null_to: None }, num_mask(x, y, num, den, 0, 0, None), &mut out);
        if let Some(s) = sentinel {
            push(Transform { core, null_to: Some(micro_to_str(s)) }, num_mask(x, y, num, den, 0, 0, Some(s)), &mut out);
        }
    }
    // diagnostic fits (never repairable): median ratio and Theil-Sen
    let pairs: Vec<(i128, i128)> = fit.iter().filter_map(|&i| match (x[i], y[i]) { (Some(a), Some(b)) => Some((a, b)), _ => None }).collect();
    let q = quantum_micro(y);
    let mut diag: Vec<(i128, i128, i128)> = vec![];
    if let Some(c) = median_f(pairs.iter().filter(|p| p.0 != 0).map(|p| p.1 as f64 / p.0 as f64).collect()) {
        for dp in [2u32, 3, 4] {
            let den = 10i128.pow(dp);
            let num = (c * den as f64).round() as i128;
            if num != 0 {
                let g = gcd(num, den);
                diag.push((num / g, den / g, 0));
            }
        }
    }
    let mut sorted = pairs.clone();
    sorted.sort();
    sorted.dedup_by_key(|p| p.0);
    if sorted.len() >= 6 {
        let h = sorted.len() / 2;
        let slopes: Vec<f64> = (0..sorted.len() - h).map(|j| (sorted[j + h].1 - sorted[j].1) as f64 / (sorted[j + h].0 - sorted[j].0) as f64).collect();
        if let Some(c) = median_f(slopes) {
            let num = (c * 10000.0).round() as i128;
            if num != 0 {
                let b = median_f(pairs.iter().map(|p| p.1 as f64 - c * p.0 as f64).collect()).unwrap_or(0.0);
                let off = ((b / q as f64).round() as i128) * q as i128;
                let g = gcd(num, 10000);
                if off != 0 {
                    diag.push((num / g, 10000 / g, off));
                }
            }
        }
    }
    diag.sort();
    diag.dedup();
    for (num, den, off) in diag {
        if off == 0 && is_pow10_ratio(num, den) {
            continue;
        }
        let t = Transform { core: Core::Affine { num: sat(num), den: sat(den), offset_micro: sat(off) }, null_to: None };
        push(t, num_mask(x, y, num, den, off, (q / 2) as i128, None), &mut out);
    }
    out
}

// ------------------------------------------------------------------ dates
pub type Ymd = (i32, u32, u32);
pub fn parse_ymd(s: &str) -> Option<Ymd> {
    let mut it = s.split('-');
    let y = it.next()?.parse().ok()?;
    let m = it.next()?.parse().ok()?;
    let d = it.next()?.get(..2)?.parse().ok()?;
    Some((y, m, d))
}
pub fn date_cands(x: &[Option<String>], y: &[Option<String>], new_idx: usize, new_name: &str) -> Vec<Cand> {
    let px: Vec<Option<Ymd>> = x.iter().map(|v| v.as_deref().and_then(parse_ymd)).collect();
    let py: Vec<Option<Ymd>> = y.iter().map(|v| v.as_deref().and_then(parse_ymd)).collect();
    let n = x.len();
    let fitk = mode_i64((0..n).step_by(2).filter_map(|i| match (px[i], py[i]) { (Some(a), Some(b)) => Some((b.0 - a.0) as i128), _ => None }));
    let mut ks: Vec<i32> = vec![0];
    ks.extend(YEAR_VOCAB);
    if let Some(k) = fitk {
        if !ks.contains(&(k as i32)) {
            ks.push(k as i32);
        }
    }
    ks.into_iter()
        .map(|k| {
            let mask: Vec<bool> = px
                .iter()
                .zip(&py)
                .map(|(a, b)| match (a, b) {
                    (None, None) => false,
                    (Some(_), None) | (None, Some(_)) => true,
                    (Some(a), Some(b)) => {
                        let clamp = a.1 == 2 && a.2 == 29 && b.2 == 28;
                        !(b.0 == a.0 + k && b.1 == a.1 && (b.2 == a.2 || clamp))
                    }
                })
                .collect();
            let (m_all, conf_all, m_held, conf_held) = count_masks(&mask);
            let core = if k == 0 { Core::Identity } else { Core::YearOffset { k } };
            Cand { new_idx, new_name: new_name.to_string(), t: Transform { core, null_to: None }, m_all, conf_all, m_held, conf_held, mask, incomplete: None }
        })
        .collect()
}

// ------------------------------------------------------------------ categorical
pub struct CatOpts {
    pub allow_recode: bool,
    pub min_code_support: u64,
    /// reference domain (all distinct non-null old values in R) when small
    pub ref_domain: Option<Vec<String>>,
    /// distinct values of the new column in N (full), when small
    pub new_domain: Option<Vec<String>>,
}
pub fn cat_cands(x: &[Option<String>], y: &[Option<String>], new_idx: usize, new_name: &str, o: &CatOpts) -> Vec<Cand> {
    let n = x.len();
    let fit: Vec<usize> = (0..n).step_by(2).collect();
    let sentinel = mode_str(fit.iter().filter_map(|&i| if x[i].is_none() { y[i].as_ref() } else { None }));
    // contingency on the fit half
    let mut cont: HashMap<&String, HashMap<&String, u64>> = HashMap::new();
    for &i in &fit {
        if let (Some(a), Some(b)) = (&x[i], &y[i]) {
            *cont.entry(a).or_default().entry(b).or_default() += 1;
        }
    }
    let mut map: Vec<(String, String)> = vec![];
    let mut support: HashMap<String, u64> = HashMap::new();
    for (a, row) in &cont {
        let tot: u64 = row.values().sum();
        let best = row.iter().max_by(|p, q| p.1.cmp(q.1).then(q.0.cmp(p.0))).unwrap();
        map.push(((*a).clone(), (*best.0).clone()));
        support.insert((*a).clone(), tot);
    }
    map.sort();
    let is_id = map.iter().all(|(a, b)| a == b);
    let mut variants: Vec<(Core, bool)> = vec![(Core::Identity, true)];
    if o.allow_recode && !is_id && !map.is_empty() {
        variants.push((Core::Recode { map: map.clone() }, false));
    }
    let mut out = vec![];
    for (core, _) in variants {
        let mut nulls: Vec<Option<String>> = vec![None];
        if sentinel.is_some() {
            nulls.push(sentinel.clone());
        }
        for null_to in nulls {
            let lookup: Option<HashMap<&str, &str>> = match &core {
                Core::Recode { map } => Some(map.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect()),
                _ => None,
            };
            let mask: Vec<bool> = x
                .iter()
                .zip(y)
                .map(|(a, b)| match (a, b) {
                    (None, None) => null_to.is_some(),
                    (None, Some(bv)) => null_to.as_deref() != Some(bv.as_str()),
                    (Some(_), None) => true,
                    (Some(av), Some(bv)) => match &lookup {
                        Some(l) => l.get(av.as_str()) != Some(&bv.as_str()),
                        None => av != bv,
                    },
                })
                .collect();
            let (m_all, conf_all, m_held, conf_held) = count_masks(&mask);
            let mut incomplete = None;
            if let Core::Recode { map } = &core {
                if let Some(dom) = &o.ref_domain {
                    let missing: Vec<&String> = dom.iter().filter(|d| support.get(*d).copied().unwrap_or(0) < o.min_code_support).collect();
                    if !missing.is_empty() {
                        incomplete = Some(format!("old codes without enough witnesses (need >= {} each): {:?}", o.min_code_support, missing));
                    }
                }
                if incomplete.is_none() {
                    if let Some(nd) = &o.new_domain {
                        let img: HashSet<&String> = map.iter().map(|m| &m.1).collect();
                        let sent = null_to.as_ref();
                        let unseen: Vec<&String> = nd.iter().filter(|v| !img.contains(v) && Some(*v) != sent).collect();
                        if !unseen.is_empty() {
                            incomplete = Some(format!("new codes outside the fitted map (unseen in witnesses): {:?}", unseen));
                        }
                    }
                }
            }
            out.push(Cand { new_idx, new_name: new_name.to_string(), t: Transform { core: core.clone(), null_to }, m_all, conf_all, m_held, conf_held, mask, incomplete });
        }
    }
    out
}

/// Human-readable sample of (old, new) witness pairs (first informative rows).
pub fn sample_pairs(x: &ColData, y: &ColData, k: usize) -> Vec<[String; 2]> {
    let show = |c: &ColData, i: usize| -> String {
        if !c.num.is_empty() {
            c.num[i].map(micro_to_str).unwrap_or_else(|| "NULL".into())
        } else {
            c.txt[i].clone().unwrap_or_else(|| "NULL".into())
        }
    };
    let n = x.num.len().max(x.txt.len());
    let mut v = vec![];
    for i in 0..n {
        let informative = if !x.num.is_empty() { x.num[i].is_some() } else { x.txt[i].is_some() };
        if informative {
            v.push([show(x, i), show(y, i)]);
            if v.len() >= k {
                break;
            }
        }
    }
    v
}

pub fn kinds_compatible(a: Kind, b: Kind) -> bool {
    (a.numeric() && b.numeric()) || (a == Kind::Date && b == Kind::Date) || (a.categorical() && b.categorical())
}

/// identity conflict mask between same-named columns of two deliveries (used for history calibration)
pub fn identity_mask(x: &ColData, y: &ColData) -> Vec<bool> {
    if !x.num.is_empty() && !y.num.is_empty() {
        x.num.iter().zip(&y.num).map(|(a, b)| a != b).collect()
    } else {
        x.txt.iter().zip(&y.txt).map(|(a, b)| a != b).collect()
    }
}
