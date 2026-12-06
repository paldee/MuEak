#!/usr/bin/env bash
# Build dcert and run dcert-A on the bundled tiny example (one REPAIR, one REFUSE, PASS columns).
# Usage: scripts/demo.sh [outdir]      (default outdir: examples/out_run; verdict.md and repair.sql are compared with examples/expected/)
# On the research box wrap it:  nice -n 15 flock /home/user/flyproj/.orchestra/cpucompute.lock scripts/demo.sh
set -euo pipefail
cd "$(dirname "$0")/.."
OUT="${1:-examples/out_run}"
cargo build --release -j 2 -p dc-cli
BIN="${CARGO_TARGET_DIR:-target}/release/dcert"
mkdir -p "$OUT"
set +e
"$BIN" check-a --old examples/tiny_old.csv --new examples/tiny_new.parquet --key id --out "$OUT/verdict.json"
code=$?
set -e
echo "exit code: $code (0 all PASS, 10 REPAIR only, 20 at least one REFUSE)"
# the repair view embeds an absolute path to the new file; normalise it before comparing with the committed copy
sed "s|read_parquet('[^']*tiny_new.parquet')|read_parquet('examples/tiny_new.parquet')|" "$OUT/repair.sql" > "$OUT/repair.norm.sql"
fail=0
diff -q "$OUT/repair.norm.sql" examples/expected/repair.sql >/dev/null || { echo "repair.sql differs from examples/expected"; fail=1; }
diff -q "$OUT/verdict.md" examples/expected/verdict.md >/dev/null || { echo "verdict.md differs from examples/expected"; fail=1; }
[ "$code" -eq 20 ] || { echo "unexpected exit code"; fail=1; }
[ "$fail" -eq 0 ] && echo "demo OK: output matches examples/expected/"
exit "$fail"
