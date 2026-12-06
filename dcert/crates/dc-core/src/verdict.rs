use crate::transform::{Kind, Transform};
use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: &str = "dcert.verdict/0.1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Decision {
    Pass,
    Repair,
    Quarantine,
}
impl Decision {
    pub fn exit_code(self) -> i32 {
        match self {
            Decision::Pass => 0,
            Decision::Repair => 10,
            Decision::Quarantine => 20,
        }
    }
}

/// The five safety-contract clauses (PRODUCT_PLAN 2.2). None = not evaluated.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Clauses {
    pub explained: Option<bool>,
    pub coverage: Option<bool>,
    pub uniqueness_mod_q: Option<bool>,
    pub lossless: Option<bool>,
    pub replay: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HypothesisDesc {
    pub ref_column: String,
    pub new_column: Option<String>,
    pub transform: Transform,
    pub description: String,
    pub m_rows: u64,
    pub conflicts: u64,
    pub explained_fraction: f64,
    pub repairable: bool,
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColumnVerdict {
    pub column: String,
    pub kind: Kind,
    pub decision: Decision,
    /// "A" paired witnesses, "digest" exact multiset digest, "none"
    pub evidence_tier: String,
    pub read_by_queries: bool,
    pub repair: Option<HypothesisDesc>,
    /// hypotheses still standing (for QUARANTINE and for ambiguity), empty if none explains the evidence
    pub surviving: Vec<HypothesisDesc>,
    pub clauses: Clauses,
    pub m_witness: u64,
    pub m_informative: u64,
    pub conflicts: u64,
    pub rho_plus: f64,
    pub reason: Option<String>,
    pub flags: Vec<String>,
    pub sample_pairs: Vec<[String; 2]>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeyReport {
    pub column: Option<String>,
    /// declared | discovered | none
    pub source: String,
    pub valid: bool,
    pub witnesses: u64,
    /// per same-named column: fraction of joined rows that agree exactly (null-safe)
    pub column_agreement: Vec<(String, f64)>,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InputInfo {
    pub source: String,
    pub digest: String,
    pub rows: u64,
    pub columns: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QueryInfo {
    pub count: u32,
    pub digest: String,
    pub default_all_columns: bool,
    pub table_name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConfigInfo {
    pub m_min: u64,
    pub min_code_support: u64,
    pub rho_plus_default: f64,
    pub history: Option<String>,
    pub config_hash: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReplayInfo {
    pub queries: u32,
    pub rows_replayed: u64,
    pub rows_excluded_conflicting: u64,
    pub equal: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BatchVerdict {
    pub decision: Decision,
    pub reasons: Vec<String>,
    pub repaired_columns: Vec<String>,
    pub quarantined_columns: Vec<String>,
    pub uncertified_columns: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Verdict {
    pub schema: String,
    pub tool_version: String,
    pub old: InputInfo,
    pub new: InputInfo,
    pub key: KeyReport,
    pub queries: QueryInfo,
    pub config: ConfigInfo,
    pub batch: BatchVerdict,
    pub columns: Vec<ColumnVerdict>,
    pub replay: Option<ReplayInfo>,
    /// text of the repair view (REPAIR only)
    pub repair_sql: Option<String>,
}
