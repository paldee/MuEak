# Integration recipes (EXAMPLES ONLY: not tested against dbt, Airflow, GitHub or any live service)
All recipes call the CLI and use its exit codes: 0 all PASS, 10 REPAIR only, 20 at least one REFUSE, 2 error. Both deliveries must be files `dcert` can read (Parquet, CSV, DuckDB) and share a key.
Policy suggestion: treat 0 as go, 10 as "apply `repair.sql` only after review (or in staging)", 20 and 2 as stop and ask a human.

## Shell wrapper (the common core)
```bash
set +e
dcert check-a --old "$PREV" --new "$NEW" --key "$KEY" --out reports/verdict.json
code=$?
set -e
case $code in
  0)  echo "no drift" ;;
  10) echo "repairable drift: review reports/verdict.md and reports/repair.sql" ;;
  *)  echo "refused or error (code $code): see reports/verdict.md"; exit 1 ;;
esac
```

## dbt (pre-hook / run-operation) -- sketch
dbt has no native hook for external binaries; the usual way is to run dcert before `dbt run` in the orchestrating script (above) after exporting the landing table and the last accepted snapshot to Parquet
(for example `COPY (SELECT * FROM raw.orders) TO 'new.parquet'` in DuckDB or your warehouse's unload). A dbt-side guard can then consume the result:
```yaml
# dbt_project.yml  (example)
on-run-start:
  - "{{ log('run scripts/drift_gate.sh before dbt run; fail the job on exit code 20', info=True) }}"
```
The honest recommendation is to keep the gate outside dbt (CI step or orchestrator) and keep dbt tests for declared expectations.

## Airflow -- sketch
```python
# example only
from airflow.operators.bash import BashOperator
drift_gate = BashOperator(
    task_id="dcert_drift_gate",
    bash_command=(
        "dcert check-a --old {{ params.prev }} --new {{ params.new }} --key {{ params.key }} "
        "--out /data/reports/{{ ds }}/verdict.json"
    ),
)
# load_task is downstream of drift_gate; a REPAIR still needs a human to apply repair.sql
```
Airflow treats any non-zero exit as failure; to accept 10 wrap the call: `dcert ... ; c=$?; [ $c -eq 0 -o $c -eq 10 ]`.

## GitHub Action -- sketch
```yaml
# .github/workflows/drift-gate.yml  (example)
name: drift-gate
on: [workflow_dispatch]
jobs:
  gate:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: cargo build --release -p dc-cli          # long first build (DuckDB); cache ~/.cargo and target
        working-directory: dcert
      - run: |
          ./target/release/dcert check-a --old data/prev.parquet --new data/new.parquet --key id --out report/verdict.json || echo "code=$?" >> "$GITHUB_STEP_SUMMARY"
        working-directory: dcert
      - uses: actions/upload-artifact@v4
        with: { name: dcert-report, path: dcert/report/ }
```
