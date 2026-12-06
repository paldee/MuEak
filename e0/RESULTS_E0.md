# RESULTS E0 (gap G7) - 2026-11-18
Protocol: PROTOCOL_E0.md (committed before any run). Raw outputs: results/ (raw_*.json per tool; aggregate_error.json; dbt_raw/*/run_results.json).
Generated tables (src/summarize.py): RESULTS_TABLES.md, which also lists every check that fired per cell. Reproduce: ./rerun.sh (~80 s, one core).
Data: seeded synthetic retail orders (60000 rows/batch), rules calibrated on seed 11, drifts applied to seed 12. Single run per cell (deterministic, no sampling noise except the seeds).

## Harness fixes made after the first execution attempt (disclosed; none changed a threshold)
1. First GE run crashed on result parsing (my bug). 2. GE-S3 column-set check initially counted my helper column `_rev`; now expected set includes it.
3. Clean control D0 initially FAILED S2b/pandera because order_id ranges differed between seeds (order_id offset by seed*1e6, an artifact);
   order_id is now 1..N in every batch (H2 extras N+1..). 4. GE string dtype check switched to ExpectColumnValuesToBeOfType(str(dtype)).
5. Soda: needed setuptools (distutils) on Py3.12; Soda date valid-min/max is unsupported for DATE, replaced by a `failed rows` check. 6. pandera `to_script` needs black, wrote YAML instead.
Because of (3), pandera/S2b H2 flags order_id>60000: that is a property of sequential IDs under volume growth (real profilers do emit ID min/max), but note it is not a "semantic" detection.

## Matrix (suite x drift) with downstream aggregate error
| scenario | agg err (total / max month) | wrong>1% | GE-S1 | dbt-S1 | Soda-S1 | GE-S3 | dbt-S3 | Soda-S3 | pandera-S2a | GE-S2b |
|---|---|---|---|---|---|---|---|---|---|---|
| D0_clean | +0.00% / 0.00% | no | pass | pass | pass | pass | pass | pass | pass | pass |
| D1_rename | -100.00% / 100.00% | YES | pass | pass | pass | FAIL | FAIL | FAIL | pass | pass |
| D2_unit_satang | +9900.00% / 9900.00% | YES | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL |
| D3_ce_to_be | -100.00% / 100.00% | YES | pass | pass | pass | FAIL | FAIL | FAIL | FAIL | FAIL |
| D4_status_remap | -100.00% / 100.00% | YES | FAIL | ERR | ERR | FAIL | ERR | ERR | FAIL | FAIL |
| D5_null_sentinel | -0.00% / 0.00% | no | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL |
| D6_swap_wh | +0.00% / 0.00% | no | pass | pass | pass | pass | pass | pass | FAIL | FAIL |
| D7_drop_coupon | +0.00% / 0.00% | no | pass | pass | pass | FAIL | FAIL | ERR | FAIL | FAIL |
| D8_rename_unit | -100.00% / 100.00% | YES | pass | pass | pass | FAIL | FAIL | FAIL | pass | pass |
| D9_gross_to_net | -7.00% / 7.00% | YES | pass | pass | pass | pass | pass | pass | FAIL | pass |
| H1_price_up8 | +8.00% / 8.00% | legit | pass | pass | pass | pass | pass | pass | FAIL | pass |
| H2_volume_up30 | +30.15% / 31.53% | legit | pass | pass | pass | FAIL | FAIL | FAIL | FAIL | FAIL |

pass = SILENT-PASS, FAIL = LOUD-FAIL, ERR = tool error (pipeline stops).

## Counts (drifts D1..D9; D0 control and H1/H2 excluded)

| suite | LOUD-FAIL | ERROR | SILENT-PASS | SILENT-PASS and aggregate wrong>1% | clean control D0 | false alarms on H1,H2 |
|---|---|---|---|---|---|---|
| GE-S1 | 3 | 0 | 6 | 4 | SILENT-PASS | 0/2 (H1:pass, H2:pass) |
| dbt-S1 | 2 | 1 | 6 | 4 | SILENT-PASS | 0/2 (H1:pass, H2:pass) |
| Soda-S1 | 2 | 1 | 6 | 4 | SILENT-PASS | 0/2 (H1:pass, H2:pass) |
| GE-S3 | 7 | 0 | 2 | 1 | SILENT-PASS | 1/2 (H1:pass, H2:FAIL) |
| dbt-S3 | 6 | 1 | 2 | 1 | SILENT-PASS | 1/2 (H1:pass, H2:FAIL) |
| Soda-S3 | 5 | 2 | 2 | 1 | SILENT-PASS | 1/2 (H1:pass, H2:FAIL) |
| pandera-S2a | 7 | 0 | 2 | 2 | SILENT-PASS | 2/2 (H1:FAIL, H2:FAIL) |
| GE-S2b | 6 | 0 | 3 | 3 | SILENT-PASS | 1/2 (H1:pass, H2:FAIL) |

## Why each SILENT-PASS happened (from the checks that did/did not fire; see results/raw_*.json)
- D1 rename (S1 all tools, pandera, S2b): the old `price` column is all NULL; range checks ignore NULLs (GE reports unexpected_percent=None, vacuous pass; dbt `between` selects only non-null; Soda invalid_count excludes missing).
  Keys-only not_null never looks at price. The silent failure is the aggregate: -100.00%.
- D8 rename+unit: same mechanism as D1.
- D3 CE->BE (S1): no date-range check exists in S1; the report window returns nothing (-100%). Caught only by a date-window check (S3) or profiler min/max (S2b, pandera).
- D6 width<->height swap: both columns stay inside any loose range (S1 has none; S3 uses 0..300). Only profiler/inferred min/max catch it (pandera, S2b). Aggregate unaffected (no report uses them).
- D9 gross->net (-7%): inside every hand-written range and inside the +-20% reconciliation band (S3); GE-S2b tolerates 2% outside min (observed 1.275% below min -> pass, tolerance-dependent); only pandera's exact-minimum check fires (27.9 < 30.0).
- D5/D7 are not silent anywhere, but D5 (-1 and 'N/A') only fires because the price range check sees -1; the aggregate error is ~0 (not material).
- S1 passes D7 (drop coupon_code): nothing references it, as expected; the pipeline downstream is also unaffected here.

## Hard negatives (legit changes; correct outcome = pass)
- H1 price +8%: all hand-written and GE-S2b suites pass (correct); pandera FAILS (exact max 3000 exceeded by clipped rows, 3240) = false alarm.
- H2 volume +30%: S1 and the others pass the row-count band; S3 fails via the +-20% revenue reconciliation (a false alarm caused by that rule, not by schema); GE-S2b fails (+30% > 1.1x row-count band, and order_id range); pandera fails via order_id max.
- No suite distinguishes real from drift by design: the tools fire on "value outside learned range", so the same mechanism that catches D2/D3/D9 also flags H1/H2 whenever it fires.

## Caveats
- Synthetic data and my own rule choices; thresholds fixed in the protocol before running. A different engineer may write different rules; S3 is an optimistic "careful engineer" ceiling that includes a schema-equality check, null-rate bounds, date window and revenue reconciliation.
- GE profiler (DataAssistant/Onboarding) does not exist in GE 1.25.0; S2b is OUR emulation of the classic recipe, not tool output. pandera infer_schema is genuine. Soda automated checks (cloud) and dbt codegen tests were not available/applicable: no Soda/dbt S2.
- GE ran on in-memory pandas, not SQL. D4 under dbt/Soda ERRORs because DuckDB refuses to compare 'paid' with INT: tool-specific, not guaranteed on other warehouses (Snowflake etc. may coerce differently or error).
- Aggregate "wrong" uses my report query on original column names. Single synthetic dataset; no real pipeline; no NYC TLC run (optional, skipped).
- ERROR counts as non-silent (pipeline stops) but not a diagnosis; Soda-S3 D7 ERR means the whole scan produced no check results.
- Pass/fail per cell is binary over many checks; a cell is LOUD-FAIL if any single check fires, including false-alarm-prone ones.
