# E0 protocol (written and committed BEFORE any experiment run) - 2026-11-18

Question (gap G7): when upstream data drifts, do standard data-quality checks, written the way a typical engineer writes
them (and as tools' auto-profilers generate them), fail loudly or pass silently? "They catch almost everything" is an
acceptable result and will be reported as such.

## 1. Tools and versions (installed in e0/venv, Python 3.12.14 via uv; full freeze in requirements_freeze.txt)
great-expectations 1.25.0; dbt-core 1.12.7 + dbt-duckdb 1.11.1; soda-core 3.5.6 + soda-core-duckdb 3.5.6; pandera 0.36.0;
duckdb 1.0.0; pandas 3.1.1; numpy 2.5.5; pyarrow 26.0.1. Telemetry off (GX_ANALYTICS_ENABLED=false,
DBT_SEND_ANONYMOUS_USAGE_STATS=false, soda scan.disable_telemetry()). No cloud accounts used.

Known limits recorded BEFORE running (so they are not post-hoc excuses):
- GE 1.x removed DataAssistant / Onboarding profiler / UserConfigurableProfiler (present in 0.x). Not available in 1.25.0.
  Therefore "S2b" is an EMULATION of the classic GE profiler recipe written by us (see 4), NOT the tool's own output. Labeled as such.
- Soda's automated monitoring / anomaly detection / suggested checks are Soda Cloud features -> not run offline. Skipped, recorded.
- dbt core has no test auto-generator (dbt-codegen is a hub package emitting column lists, not tests) -> no dbt S2.
- pandera `infer_schema` is a genuine tool-generated schema (S2a).
- GE runs on in-memory pandas DataFrames (pandas datasource), not SQL (no duckdb_engine installed). Soda and dbt run on DuckDB SQL.

## 2. Clean base table (seeded synthetic retail orders; no downloads; NYC TLC dropped as optional, not run)
`batch` columns: order_id INT (unique), order_date DATE (2025, monthly seasonality weights), customer_id INT (1..20000),
price DOUBLE (lognormal(5.7,1.0) clipped [30,3000], 2 dp, 2% NULL), qty INT (1..10), status_code INT (1 paid 60%, 2 shipped 30%,
3 cancelled 10%), coupon_code VARCHAR (60% NULL else SAVE10/SAVE20/FREESHIP/VIP5), width DOUBLE (U(5,50), 5% NULL),
height DOUBLE (U(60,200), 5% NULL). N=60000 rows. Generator seeds: base/reference = 11 (rules are derived/calibrated from this);
test batch = seed 12 (a fresh draw of the same generator, N=60000), so clean-control false alarms are measurable.
Drifts are applied to the seed-12 batch.

## 3. Downstream aggregate (the "report")
Using the ORIGINAL column names, as the unchanged downstream query would:
`SELECT strftime(order_date,'%Y-%m') m, SUM(price*qty) FROM batch WHERE order_date BETWEEN '2025-01-01' AND '2025-12-31'
AND CAST(status_code AS VARCHAR) IN ('1','2') GROUP BY 1` (NULL sum -> 0; missing month -> 0).
Truth = same query on the undrifted seed-12 batch. agg_wrong = window total OR any month deviates by >1% in relative terms.
For hard negatives the aggregate legitimately changes; they are marked "legit" and the correct suite outcome is PASS (a LOUD-FAIL is a false alarm).

## 4. Check suites (fixed here; thresholds are NOT tuned after seeing results)
S1 "typical hand-written" (implemented identically in GE, dbt, Soda): not_null(order_id, order_date, customer_id); unique(order_id);
accepted_values(status_code in 1,2,3); price between 0 and 100000 (NULLs ignored, tool default); qty between 1 and 100;
table row_count between 0.5x and 2x base (30000..120000). Nothing on coupon_code, width, height, price null-rate, schema, report.
S3 "careful engineer" (ceiling, S1 plus; GE, dbt, Soda): schema columns exactly equal base set; price null fraction <= 5%;
coupon_code null fraction in [0.5,0.7]; width and height between 0 and 300 and null fraction <= 10%; order_date within 2025;
coupon_code values in {SAVE10,SAVE20,FREESHIP,VIP5} (NULL ok); reconciliation: report window total revenue within +-20% of base revenue.
S2a pandera `infer_schema` fitted on base (seed 11), default options (dtypes, nullable, in_range min/max, no strict), validated lazily on batch.
S2b GE profiler EMULATION (rules per column from base): column exists; dtype matches; not_null mostly=1.0 if base has no nulls; numeric/date between
base min..max with mostly=0.98; value_set if <=10 distinct non-null values (mostly=0.98... null ignored); table row count between 0.9x and 1.1x base.

## 5. Drift injections on the seed-12 batch (D0 = clean control)
D0 clean control. D1 rename price->unit_price with permissive ingestion: table has `price` (all NULL) and `unit_price` (old values).
D2 unit baht->satang: price*100. D3 CE->BE: order_date + 543 years. D4 status_code 1,2,3 -> 'paid','shipped','cancelled' (VARCHAR).
D5 null sentinel: price NULL->-1, coupon_code NULL->'N/A', width/height NULL->-1. D6 swap width<->height values.
D7 drop coupon_code column. D8 rename+unit: `price` all NULL, `unit_price_satang`=price*100.
D9 definition gross->net: price*0.93 (2 dp). Hard negatives (legit, should PASS): H1 price +8% (2 dp). H2 seasonal volume +30% (30% extra rows, new order_ids, resampled).

## 6. Outcome per (suite, drift)
Per check: pass / fail / error (tool exception: missing column, SQL error, type error). Suite outcome: any fail -> LOUD-FAIL; else any error -> ERROR;
else SILENT-PASS. Also record which checks fired. A pre-registered consequence: ERROR/LOUD-FAIL both stop the pipeline (non-silent); for H1/H2 a non-pass is a false alarm.
Counting rule reported: silent drift types per suite among D1..D9 (silent = SILENT-PASS AND agg_wrong; also report SILENT-PASS with agg not wrong separately).

## 7. Execution
`nice -n 15 flock /home/user/research/cpucompute.lock ...`, OMP/MKL threads 1, sequential (1 process), no gpu.lock/cpu.lock. Raw tool outputs in results/.
