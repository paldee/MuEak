use serde::{Deserialize, Serialize};

/// Coarse column kind. Int/Num are both numeric (compared as exact micro-units); Int/Text are categorical-capable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Int,
    Num,
    Date,
    Text,
}
impl Kind {
    pub fn numeric(self) -> bool {
        matches!(self, Kind::Int | Kind::Num)
    }
    pub fn categorical(self) -> bool {
        matches!(self, Kind::Int | Kind::Text)
    }
    pub fn from_duckdb(t: &str) -> Kind {
        let u = t.to_ascii_uppercase();
        match u.as_str() {
            "TINYINT" | "SMALLINT" | "INTEGER" | "BIGINT" | "HUGEINT" | "UTINYINT" | "USMALLINT" | "UINTEGER" | "UBIGINT" => Kind::Int,
            "FLOAT" | "DOUBLE" | "REAL" => Kind::Num,
            "DATE" => Kind::Date,
            _ if u.starts_with("DECIMAL") => Kind::Num,
            _ => Kind::Text,
        }
    }
}

/// Core value transform: `new = core(old)` (the direction the upstream applied).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Core {
    Identity,
    /// new = old * 10^k (k != 0). The unit vocabulary.
    Scale { k: i32 },
    /// new = old * num/den + offset (micro-units). Diagnostic only: never auto-repaired.
    Affine { num: i64, den: i64, offset_micro: i64 },
    /// calendar year offset (e.g. +543 CE->BE). new = old + k years, same month/day.
    YearOffset { k: i32 },
    /// categorical recode old -> new (as canonical strings).
    Recode { map: Vec<(String, String)> },
}

/// Depth-2 composition: sentinel map (old NULL -> literal in new) after the core transform.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub core: Core,
    /// literal (text form) that the new column holds where the old column was NULL
    pub null_to: Option<String>,
}

pub const SCALE_VOCAB: std::ops::RangeInclusive<i32> = -6..=6;
pub const YEAR_VOCAB: [i32; 2] = [543, -543];

impl Transform {
    pub fn identity() -> Self {
        Transform { core: Core::Identity, null_to: None }
    }
    pub fn is_identity(&self) -> bool {
        self.core == Core::Identity && self.null_to.is_none()
    }
    /// Whether the transform is a named, exactly invertible member of the repair vocabulary.
    pub fn in_vocabulary(&self) -> bool {
        match &self.core {
            Core::Identity => true,
            Core::Scale { k } => SCALE_VOCAB.contains(k) && *k != 0,
            Core::YearOffset { k } => YEAR_VOCAB.contains(k),
            Core::Affine { .. } => false,
            Core::Recode { map } => {
                let mut imgs: Vec<&String> = map.iter().map(|m| &m.1).collect();
                imgs.sort();
                imgs.dedup();
                imgs.len() == map.len()
            }
        }
    }
    pub fn describe(&self) -> String {
        let c = match &self.core {
            Core::Identity => "identity".to_string(),
            Core::Scale { k } => format!("scale 10^{k}"),
            Core::Affine { num, den, offset_micro } => {
                format!("affine x*{num}/{den} + {}", micro_to_str(*offset_micro as i128))
            }
            Core::YearOffset { k } => format!("year offset {k:+}"),
            Core::Recode { map } => {
                let s: Vec<String> = map.iter().take(8).map(|(a, b)| format!("{a}->{b}")).collect();
                format!("recode {{{}{}}}", s.join(", "), if map.len() > 8 { ", ..." } else { "" })
            }
        };
        match &self.null_to {
            Some(s) => format!("{c} + NULL->{s}"),
            None => c,
        }
    }
}

/// micro-units (1e-6) to a trimmed decimal string.
pub fn micro_to_str(v: i128) -> String {
    let neg = v < 0;
    let a = (v as i128).abs();
    let (i, f) = (a / 1_000_000, a % 1_000_000);
    let mut s = if f == 0 { format!("{i}") } else { format!("{i}.{:06}", f).trim_end_matches('0').to_string() };
    if neg {
        s.insert(0, '-');
    }
    s
}

pub fn quote_ident(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}
pub fn quote_str(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}
fn lit(v: &str, kind: Kind) -> String {
    if kind.numeric() { v.to_string() } else { quote_str(v) }
}

/// Decimal literal for 10^e (exact, e may be negative).
fn pow10_lit(e: i32) -> String {
    if e >= 0 { format!("1{}", "0".repeat(e as usize)) } else { format!("0.{}1", "0".repeat((-e - 1) as usize)) }
}

impl Transform {
    /// SQL expression computing the REFERENCE-side value from the NEW column `new_col` (the inverse g^-1).
    /// Returns None for non-invertible / non-vocabulary transforms.
    pub fn inverse_expr(&self, new_col: &str, new_kind: Kind, ref_type: &str, ref_kind: Kind) -> Option<String> {
        if !self.in_vocabulary() {
            return None;
        }
        let n = quote_ident(new_col);
        let base = match &self.core {
            Core::Identity => format!("CAST({n} AS {ref_type})"),
            Core::Scale { k } => format!("CAST(CAST({n} AS DECIMAL(24,6)) * {} AS {ref_type})", pow10_lit(-*k)),
            Core::YearOffset { k } => format!("CAST(CAST({n} AS DATE) - INTERVAL {k} YEAR AS {ref_type})"),
            Core::Recode { map } => {
                let whens: Vec<String> = map
                    .iter()
                    .map(|(o, nw)| format!("WHEN {} THEN {}", lit(nw, new_kind), lit(o, ref_kind)))
                    .collect();
                format!("CAST(CASE {n} {} ELSE NULL END AS {ref_type})", whens.join(" "))
            }
            Core::Affine { .. } => return None,
        };
        Some(match &self.null_to {
            Some(s) => format!("CASE WHEN {n} = {} THEN NULL ELSE {base} END", lit(s, new_kind)),
            None => base,
        })
    }
}
