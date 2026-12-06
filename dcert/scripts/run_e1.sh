#!/usr/bin/env bash
# E1 runner wrapper (CPU only; never takes gpu.lock / cpu.lock). Refuses without results/e1/APPROVED_e1 (the binary checks too: exit 4),
# a FROZEN prereg_e1.json and matching sha256 of code and data (exit 5). Resumable: rerun after exit 3 (finished job ids are skipped).
#   nice -n 15 flock /home/user/research/cpucompute.lock is applied here; do NOT wrap this script in another flock (deadlock on the same lock).
#   ONE lock holder starts E1_SHARDS (default 4 = prereg params.review.shards; AGENTS.md: <= 4 processes) shard processes, each with its own
#   episodes.s<k>of<n>.jsonl and work dir, waits for all of them and then scores. The 7,200 s cap applies to every shard (cumulative over reruns).
# usage: scripts/run_e1.sh [--phases e0,null,inj,full,abl] [--max-jobs N]
set -uo pipefail
cd "$(dirname "$0")/.."
[ -e results/e1/APPROVED_e1 ] || { echo "refused: no owner approval file results/e1/APPROVED_e1"; exit 4; }
mkdir -p results/e1
LOCK=/home/user/research/cpucompute.lock
N="${E1_SHARDS:-4}"
nice -n 15 flock "$LOCK" cargo build --release -j 2 -p dc-cli || exit 2
BIN="${CARGO_TARGET_DIR:-target}/release/dcert-e1"
export DCERT_E1_LOCKED=1 BIN N
nice -n 15 flock "$LOCK" bash -c '
  pids=(); worst=0
  for k in $(seq 0 $((N-1))); do
    "$BIN" run --root . --prereg ../prereg_e1.json --results results/e1 --data data/e1 --shard "$k/$N" "$@" >> "results/e1/run.s${k}.log" 2>&1 &
    pids+=($!)
  done
  for p in "${pids[@]}"; do wait "$p"; c=$?; [ "$c" -gt "$worst" ] && worst=$c; done
  exit $worst' _ "$@"
code=$?
tail -n 3 results/e1/run.s*.log
[ "$code" -ne 0 ] && { echo "e1: shards ended with exit $code (0 done, 3 partial, 4 no approval, 5 not frozen / hash mismatch, 6 over budget, 42 cap); no verdict written"; exit "$code"; }
nice -n 15 flock "$LOCK" "$BIN" score --results results/e1
exit $?
