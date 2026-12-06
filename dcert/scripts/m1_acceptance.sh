#!/usr/bin/env bash
# M1 acceptance: 12 E0 scenarios x 5 seeds x 2 modes (REPORT: registered revenue report; ALL: Q = every column),
# plus the out-of-algebra / envelope extras. Prints the decision matrix, writes results/m1_acceptance.json.
# CPU only; never takes gpu.lock / cpu.lock. Pass --no-extras to run only the 12 core scenarios.
set -euo pipefail
cd "$(dirname "$0")/.."
LOCK=/home/user/research/cpucompute.lock
EXTRAS="--extras"; [ "${1:-}" = "--no-extras" ] && EXTRAS=""
WORK="${DCERT_WORK:-$(pwd)/results/tmp}"
mkdir -p results "$WORK"
nice -n 15 flock "$LOCK" cargo build --release -j 2 -p dc-cli
nice -n 15 flock "$LOCK" ${CARGO_TARGET_DIR:-target}/release/dcert bench --dir "$WORK" --out results/m1_acceptance.json --seeds 5 $EXTRAS
