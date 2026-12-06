#!/usr/bin/env bash
# E2-A runner wrapper (CPU only; never takes gpu.lock / cpu.lock). Refuses without results/a/e2a/APPROVED_e2a (binary also checks: exit 4),
# a FROZEN prereg_e2a.json and matching sha256 of code and data (exit 5). Resumable (rerun after exit 3). ONE lock holder starts E2A_SHARDS (default 4)
# shard processes, waits for all and then scores. Do NOT wrap this script in another flock (same lock => deadlock).
# usage: scripts/run_e2a.sh [--phases audit,null,inj,full,abl,frontier] [--max-jobs N]
# exit: 0 done, 3 partial, 4 no approval, 5 not frozen / hash or params mismatch, 6 projected over budget, 7 instrument invalid, 42 cap reached or a kill line fired
# budget: cap 3,000 s per shard (E2A-D1; was 2,550), cumulative over invocations (4 shards = 3.33 CPU-hours; owner approved the raise 2026-11-19)
set -uo pipefail
cd "$(dirname "$0")/.."
[ -e results/a/e2a/APPROVED_e2a ] || { echo "refused: no owner approval file results/a/e2a/APPROVED_e2a"; exit 4; }
mkdir -p results/a/e2a
LOCK=/home/user/flyproj/.orchestra/cpucompute.lock
N="${E2A_SHARDS:-4}"
nice -n 15 flock "$LOCK" cargo build --release -j 2 -p dc-cli || exit 2
BIN="${CARGO_TARGET_DIR:-target}/release/dcert-e2a"
export DCERT_E2A_LOCKED=1 BIN N
nice -n 15 flock "$LOCK" bash -c '
  pids=(); worst=0
  for k in $(seq 0 $((N-1))); do
    "$BIN" run --root . --prereg ../prereg_e2a.json --results results/a/e2a --data data/a --shard "$k/$N" "$@" >> "results/a/e2a/run.s${k}.log" 2>&1 &
    pids+=($!)
  done
  for p in "${pids[@]}"; do wait "$p"; c=$?; [ "$c" -gt "$worst" ] && worst=$c; done
  exit $worst' _ "$@"
code=$?
tail -n 3 results/a/e2a/run.s*.log
[ "$code" -ne 0 ] && { echo "e2a: shards ended with exit $code; no verdict written"; exit "$code"; }
nice -n 15 flock "$LOCK" "$BIN" score --results results/a/e2a
exit $?
