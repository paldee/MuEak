#!/usr/bin/env python3
"""Builds the machine-readable preregs prereg_e2a.json / prereg_meas_a.json.
Reads: compiled params from the binary (`dcert-e2a params` / `dcert-meas params`), sha256 of every code file listed below, data sha256 from
results/a/manifests/*.manifest.json (the manifest of the holdout H holds only its hash, row count and schema; this script never opens a parquet file).
The status is kept unless --status '<text>' is given; a text starting with FROZEN also records doc_sha256 (the human prereg text) and is refused when a
data hash is missing. This script is excluded from code_sha256 (it writes that block).
usage: a_build_prereg.py {e2a|meas} [--status 'THRESHOLD-LOCKED ...' | --status 'FROZEN ...']   (run from dcert/; writes ../prereg_<which>.json)"""
import hashlib, json, os, subprocess, sys

BIN = os.environ.get("CARGO_TARGET_DIR", "target") + "/release/"
# every source file compiled into the two binaries (one library crate: a change anywhere changes both), plus per-experiment tests / scripts
COMMON = ["Cargo.lock", "Cargo.toml", "crates/dc-cli/Cargo.toml", "crates/dc-cli/src/lib.rs", "crates/dc-cli/src/check_a.rs", "crates/dc-cli/src/bench.rs",
          "crates/dc-core/src/lib.rs", "crates/dc-core/src/transform.rs", "crates/dc-core/src/verdict.rs",
          "crates/dc-engine/src/lib.rs", "crates/dc-engine/src/fit.rs", "crates/dc-engine/src/naive.rs", "crates/dc-engine/src/pipeline.rs", "crates/dc-engine/src/replay.rs",
          "crates/dc-engine/src/stats.rs", "crates/dc-engine/src/dcert_a.rs", "crates/dc-engine/src/audit.rs", "crates/dc-engine/src/report.rs", "crates/dc-io/src/lib.rs", "crates/dc-gen/src/lib.rs",
          "crates/dc-cli/src/e1/sha256.rs", "crates/dc-cli/src/e1/score.rs", "crates/dc-cli/src/e1/eval.rs", "crates/dc-cli/src/e1/inject.rs", "crates/dc-cli/src/e1/mod.rs",
          "crates/dc-cli/src/e1/runner.rs", "crates/dc-cli/src/e1/synth.rs",
          "crates/dc-cli/src/e2a/mod.rs", "crates/dc-cli/src/e2a/arms.rs", "crates/dc-cli/src/e2a/episode.rs", "crates/dc-cli/src/e2a/runner.rs", "crates/dc-cli/src/e2a/score.rs",
          "crates/dc-cli/src/meas/mod.rs", "crates/dc-cli/tests/common/mod.rs", "crates/dc-engine/tests/dcert_a.rs", "scripts/a_prep_off.py"]
E2A = COMMON + ["crates/dc-cli/src/bin/dcert_e2a.rs", "crates/dc-cli/tests/e2a_synth.rs", "crates/dc-cli/tests/fixtures/e1_half_swaps.json", "crates/dc-cli/tests/fixtures/ror_types_v1.45_extract.csv",
                "scripts/run_e2a.sh"]
MEAS = COMMON + ["crates/dc-cli/src/bin/dcert_meas.rs", "crates/dc-cli/tests/meas_synth.rs", "scripts/run_meas_a.sh"]
DATA = {"e2a": {"off_H": "8a2ab9ba", "off_h0": "3dc10b54", "off_m2": "1c2d438c", "off_m1": "eac88dec"},
        "meas": {"off_m2": "1c2d438c", "off_m1": "eac88dec", "off_h0": "3dc10b54", "off_a": "d8315cc6", "off_b": "09cc7403", "off_c": "3f4070df"}}
DOC = {"e2a": "PREREG_E2A_DRAFT.md", "meas": "PREREG_MEAS_A_DRAFT.md"}

def sha(p):
    h = hashlib.sha256()
    h.update(open(p, "rb").read())
    return h.hexdigest()

def main():
    which = sys.argv[1]
    status = sys.argv[sys.argv.index("--status") + 1] if "--status" in sys.argv else None
    exe = BIN + ("dcert-e2a" if which == "e2a" else "dcert-meas")
    params = json.loads(subprocess.check_output([exe, "params"]))
    files = E2A if which == "e2a" else MEAS
    code = {f: sha(f) for f in files}
    data = {}
    for name, rev in DATA[which].items():
        data[name] = json.load(open(f"results/a/manifests/off_{rev}.manifest.json"))["sha256"]
    path = "../prereg_e2a.json" if which == "e2a" else "../prereg_meas_a.json"
    cur = json.load(open(path)) if os.path.exists(path) else {}
    cur.update({"params": params, "code_sha256": code, "data_sha256": data,
                "code_sha256_note": "paths relative to lines/SCHEMA-DRIFT/dcert/; scripts/a_build_prereg.py is excluded (it writes this block)"})
    if status:
        if status.startswith("FROZEN"):
            if any(not v or len(v) != 64 for v in data.values()):
                sys.exit("refusing to freeze: a data sha256 is missing")
            cur["doc_sha256"] = sha("../" + DOC[which])
        cur["status"] = status
    json.dump(cur, open(path, "w"), indent=1, ensure_ascii=False)
    open(path, "a").write("\n")
    print(which, "->", path, "code files", len(code), "status", cur.get("status"))

if __name__ == "__main__":
    main()
