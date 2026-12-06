//! dc-engine: hypothesise (closed-form fits), certify (safety contract), replay, mutation envelope, mixed-regime check.
pub mod audit;
pub mod dcert_a;
pub mod fit;
pub mod naive;
pub mod pipeline;
pub mod replay;
pub mod report;
pub mod stats;
pub use pipeline::{check, check_ex, load_history, Ablate, Options};
