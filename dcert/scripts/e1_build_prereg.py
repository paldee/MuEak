#!/usr/bin/env python3
"""Regenerate ../prereg_e1.json from the compiled constants (dcert-e1 params) and the current code hashes (dcert-e1 hashes).
Keeps the current status (DRAFT / THRESHOLD-LOCKED) unless --freeze '<text>' is given (the freeze is the supervisor's act, after review). Data hashes stay PLACEHOLDER until fetched.
usage: python3 scripts/e1_build_prereg.py [--freeze 'FROZEN <date> by <who> (review ...)'] [--data-sha off_h0=..,off_a=..,off_b=..]"""
import argparse, json, os, subprocess, sys
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.path.join(os.environ.get("CARGO_TARGET_DIR", os.path.join(ROOT, "target")), "release", "dcert-e1")
CODE = ["crates/dc-cli/src/e1/mod.rs", "crates/dc-cli/src/e1/eval.rs", "crates/dc-cli/src/e1/inject.rs", "crates/dc-cli/src/e1/runner.rs",
        "crates/dc-cli/src/e1/score.rs", "crates/dc-cli/src/e1/sha256.rs", "crates/dc-cli/src/e1/synth.rs", "crates/dc-cli/src/bin/dcert_e1.rs",
        "crates/dc-cli/src/bench.rs", "crates/dc-cli/src/lib.rs", "crates/dc-cli/Cargo.toml", "crates/dc-cli/tests/e1_synth.rs",
        "crates/dc-engine/src/pipeline.rs", "crates/dc-engine/src/fit.rs", "crates/dc-engine/src/replay.rs", "crates/dc-engine/src/stats.rs",
        "crates/dc-engine/src/naive.rs", "crates/dc-engine/src/lib.rs", "crates/dc-core/src/transform.rs", "crates/dc-core/src/verdict.rs",
        "crates/dc-core/src/lib.rs", "crates/dc-io/src/lib.rs", "crates/dc-gen/src/lib.rs", "Cargo.toml", "Cargo.lock",
        "scripts/e1_prep_off.py", "scripts/e1_fetch_tlc.py", "scripts/run_e1.sh", "scripts/e1_build_prereg.py"]
def main():
    ap = argparse.ArgumentParser(); ap.add_argument("--freeze"); ap.add_argument("--data-sha")
    a = ap.parse_args()
    params = json.loads(subprocess.check_output([BIN, "params"]))
    code = json.loads(subprocess.check_output([BIN, "hashes", "--root", ROOT] + [c for c in CODE if c != "scripts/e1_build_prereg.py"]))
    out = os.path.join(os.path.dirname(ROOT), "prereg_e1.json")
    old = json.load(open(out)) if os.path.exists(out) else {}
    doc = old
    doc["params"] = params
    doc["code_sha256"] = code
    doc["code_sha256_note"] = "paths relative to lines/SCHEMA-DRIFT/dcert/; scripts/e1_build_prereg.py is excluded (it writes this block)"
    if a.data_sha:
        for kv in a.data_sha.split(","):
            k, v = kv.split("="); doc["data_sha256"][k] = v
    if a.freeze:
        if not a.freeze.startswith("FROZEN"):
            sys.exit("--freeze text must start with FROZEN")
        if any(str(v).startswith("PLACEHOLDER") for k, v in doc["data_sha256"].items() if k.startswith("off_")):
            sys.exit("refusing to freeze: OFF data sha256 are still placeholders (download + prep first)")
        import hashlib
        doc["doc_sha256"] = hashlib.sha256(open(os.path.join(os.path.dirname(ROOT), "PREREG_E1_DRAFT.md"), "rb").read()).hexdigest()
        doc["status"] = a.freeze
    json.dump(doc, open(out, "w"), indent=1, ensure_ascii=False); open(out, "a").write("\n")
    print("wrote", out, "status:", doc["status"][:60])
if __name__ == "__main__":
    main()
