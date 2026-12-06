#![allow(dead_code)]
use std::path::PathBuf;

pub fn tmp(name: &str) -> PathBuf {
    let p = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("dcert_tests").join(name);
    std::fs::create_dir_all(&p).unwrap();
    p
}

pub fn schema_validate(v: &dc_core::Verdict) {
    let schema: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../schema/verdict.schema.json")).unwrap()).unwrap();
    let inst = serde_json::to_value(v).unwrap();
    let validator = jsonschema::validator_for(&schema).expect("schema compiles");
    let errs: Vec<String> = validator.iter_errors(&inst).map(|e| e.to_string()).collect();
    assert!(errs.is_empty(), "verdict violates schema: {errs:?}");
}
