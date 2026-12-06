#!/usr/bin/env bash
# MEAS-A runner wrapper (CPU only; never gpu.lock / cpu.lock). Exit 4 without results/a/meas/APPROVED_meas_a, 5 not frozen / mismatch, 6 over budget, 42 cap.
# Single process (4 pairs, sequential). The holdout H is not among its inputs.
set -uo pipefail
cd "$(dirname "$0")/.."
[ -e results/a/meas/APPROVED_meas_a ] || { echo "refused: no owner approval file results/a/meas/APPROVED_meas_a"; exit 4; }
mkdir -p results/a/meas
LOCK=/home/user/flyproj/.orchestra/cpucompute.lock
nice -n 15 flock "$LOCK" cargo build --release -j 2 -p dc-cli || exit 2
BIN="${CARGO_TARGET_DIR:-target}/release/dcert-meas"
export DCERT_MEAS_LOCKED=1
nice -n 15 flock "$LOCK" "$BIN" run --root . --prereg ../prereg_meas_a.json --results results/a/meas --data data/a "$@" >> results/a/meas/run.log 2>&1
code=$?
tail -n 3 results/a/meas/run.log
exit $code
