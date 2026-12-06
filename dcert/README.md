# dcert-A: repair-by-default for schema/representation drift, with named refusals

`dcert check-a` compares a **new delivery** of a table with the **last accepted one**, using the rows present in both (the "witnesses", joined on a key).
For every column it answers one of three things:

| decision | meaning |
|---|---|
| **PASS** | the column agrees with the old delivery (within tau = 5% of witnesses); nothing to do |
| **REPAIR** | one explanation from a small typed algebra fits (power-of-ten unit change, year offset, injective recode, NULL <-> sentinel, rename / column swap) and no rival explanation is separable; a repair view (`repair.sql`) is written |
| **REFUSE(class)** | the tool will not guess. The class names why, and the report says what would resolve it |

Refusal classes: `AMBIGUOUS_SCALE`, `AMBIGUOUS_SWAP`, `AMBIGUOUS_RECODE`, `FEW_WITNESSES`, `NON_VOCABULARY_FIT` (e.g. gross -> net x0.93: diagnosed, never applied),
`MIXED_REGIME`, `PARTIAL_UNIT`, `HEAVY_REVISION`, `NEAR_CONSTANT_TARGET`.
In addition it writes an **audit** section: cells that changed on records whose version/edit-clock column did not move.

Read "Honest limits" below before relying on it. This is a research tool with one real dataset pair of evidence.

## Install / build
Requires a Rust toolchain (stable) and a C++ compiler (DuckDB is compiled in, feature `bundled`; no system DuckDB needed).
```bash
cd dcert
cargo build --release -j 2        # first build compiles DuckDB: ~17 min on 2 cores; incremental builds 1-2 min
# binary: $CARGO_TARGET_DIR/release/dcert  (default target/release/dcert)
```

## Quickstart (bundled example, a few seconds after the build)
`examples/tiny_old.csv` (old delivery, CSV) and `examples/tiny_new.parquet` (new delivery, Parquet): 400 rows, key `id`, columns
`price, qty, weight, last_modified_t`. Synthetic: `price` was switched from baht to satang (x100), `weight` is now net (x0.93 of gross), the rest is untouched.
```bash
scripts/demo.sh        # builds, runs, and compares with examples/expected/ ; exit 0 = reproduced
# or by hand:
dcert check-a --old examples/tiny_old.csv --new examples/tiny_new.parquet --key id --out out/verdict.json
```
Output (exit code 20 because one column is refused):
```
dcert-A: 3 PASS, 1 REPAIR, 1 REFUSE; report out/verdict.json
  price   Repair  price <- price via scale 10^2
  weight  Refuse NON_VOCABULARY_FIT weight <- weight via affine x*93/100 + 0
```
- `price`: **REPAIR**, `repair.sql` creates view `batch__repaired` that divides by 100 (see `examples/expected/repair.sql`).
- `weight`: **REFUSE / NON_VOCABULARY_FIT**: a constant factor 0.93 fits perfectly but is a definition change (net vs gross), not a unit; the tool will not apply it.
- `id`, `qty`, `last_modified_t`: **PASS**.
`examples/make_example.py` regenerates the pair (needs python3 + duckdb).

## CLI reference: `dcert check-a`
```
dcert check-a --old OLD --new NEW --key KEY --out verdict.json [options]
```
| option | meaning |
|---|---|
| `--old`, `--new` | the two deliveries: `file.parquet`, `file.csv` or `file.duckdb[:table]` (default table `batch`). `--ref` is an alias of `--old` |
| `--key` | **required**. Key column present in both, used to join witnesses |
| `--out` | JSON output `{"verdict": ..., "audit": ...}` (per-column decision, class, conflict rate, nearest rival, witness counts) |
| `--report` | Markdown report path (default: `--out` with extension `.md`) |
| `--repair-sql` | where to write the repair view (only when at least one REPAIR; default `repair.sql` next to `--out`) |
| `--edit-clock` | edit-clock column(s) for the audit, comma list (default `last_modified_t`; empty or absent column = no audit) |
| `--other-clocks` | other version fields (default `rev,last_updated_t`) |
| `--tau` | conflict tolerance, default 0.05 (the frozen configuration) |
| `--no-audit` | skip the audit |
| `--guards-only` | run the simpler "naive + guards" arm instead (comparison/ablation) |

Exit codes: **0** all PASS, **10** REPAIR (no refusal), **20** at least one REFUSE, **2** error.
Note: `check-a` has no registered-query option (that belongs to the older `dcert check`, the E1 certificate pipeline, which is not recommended; see limits).
The other thresholds (minimum 30 informative witnesses, 30 distinguishing rows, 0.80 / 0.20 margin) are fixed in `Params::default()` and not CLI flags.
The repair view embeds the absolute path of the new file; edit it if you move the file.

## How to read the report (`verdict.md`)
1. Header: mode, key, tau and margin constants.
2. **Repairs**: column, the fitted explanation, conflict share among witnesses, nearest rival with (distinguishing rows, rows where our explanation wins, rows where the rival wins).
3. **Refusals**: column, class, the reason (rival named when ambiguous), and what would resolve it (more witnesses, a declared unit/column mapping, ...). Treat a refusal as "a human decides", not as "the data is bad".
4. **Audit**: among joined records whose edit clock did not move, how many have changed cells (U1), and how many have no version field moved at all (U2), with the kind of change
   (null_backfill, recount, precision_change, recode, constant_factor, other) and one example per column. Kinds are a heuristic detector, not adjudicated. (In the tiny example the audit shows 100% U1 because the demo changed every value without touching the clock.)

## Honest limits (from the E2-A / MEAS-A results, 2026-11-19)
- **One real dataset pair** (Open Food Facts snapshots, 28 days apart). Every positive drift in the evaluation is **injected**; no real drift is in the E2-A test. The pair is retrospective and one source only.
  Nothing is shown for other sources, prospective use, or categorical/date columns (no mixed-regime check for them).
- Evidence: 0 wrong repairs in 1,631 injected episodes (upper 95% CI end 0.65% primary, 0.36% frontier); 0 of 165 untouched cells acted on; same coverage as a naive best-fit on the primary set (260/260).
  The naive best fit made 48/564 wrong repairs (all gross -> net x0.93 cases).
- **Trade-off (A5 fired)**: on the stress frontier (few witnesses, extra revisions) dcert-A repairs 201/1,014 episodes versus 560 for naive and 357 for naive+guards, and was wrong in 0 versus 79 and 15.
  Where plain guards are right and nothing else is wrong, dcert-A kept only 199/351 = 0.567 of the exact repairs. The margin rule is **not free**; "naive+guards" (`--guards-only`) is a legitimate, less conservative setting. dcert-A's clearest edge is on confusable swaps of zero-heavy columns.
- **No audit claim**: the adjudication of the audit by an independent model is still owed (A6 INCOMPLETE; named-pattern coverage 0.631). The audit is a descriptive aid.
- **Claim (a) is dead**: "undeclared upstream reprocessing is frequent" was not supported (1 of 4 pairs showed value changes on unedited records; and those records had another clock, `last_updated_t`, moved). Do not repeat it.
- The E1 certificate pipeline (`dcert check`) refused almost everything on real data (false quarantine 157/165) and is not a usable product; it is kept for the record.
- Known risk, **not fixed because the file is hashed into the frozen preregistrations**: the normalised replay view in `crates/dc-engine/src/replay.rs` uses `CAST(... AS DECIMAL(24,6))`, which can fail on non-numeric strings in numeric-typed columns.
  (The `repair.sql` produced by `check-a` has the same form: use `TRY_CAST` if your data can contain such values.) Fixing it would change a frozen hash; it needs a new prereg or an explicit deviation record.
- Needs witnesses: rows re-delivered in both versions. Append-only feeds with no overlap get no repair.

## Relation to prior work (no novelty claim for the fit)
The fitting layer is prior art: Affidavit (Fink, Meilicke, Stuckenschmidt, EDBT 2020) explains differences between table snapshots with noise-tolerant function induction; Explain-Da-V (Shraga and Miller, arXiv 2301.13095)
explains data changes with regression and decision trees; TDE does unit conversion by example. Our closed-form fits are re-implementations in that spirit. What we add, at search level only (we did not find it, which is not proof that it does not exist):
the **named-refusal contract** (a closed list of ambiguity classes, with the competing explanation reported), the measured **safety/coverage trade-off curve**, and a packaged CLI. We have not compared against Affidavit or Explain-Da-V runs.
Great Expectations and dbt tests check declared expectations (schema, ranges, uniqueness) on one dataset; they detect that something changed but do not propose or apply a transform. dcert-A is complementary: run those checks and use dcert-A when a
delivery changes representation. See `../reviews/NOVELTY_AUDIT_2026-11-18.md`, `../RESULTS_E2A_MEASA_2026-11-19.md`.

## Other docs
`docs/INTEGRATION.md` (dbt / Airflow / GitHub Action examples, untested against live services) · `docs/THESIS_GUIDE_TH.md` (Thai guide for the thesis) · `DECISIONS.md` · `schema/verdict.schema.json` (E1 verdict only).

## Layout
`crates/dc-core` (algebra, verdict types) · `dc-io` (DuckDB session, sources, key logic) · `dc-engine` (fit, `dcert_a.rs`, audit, report, replay) · `dc-gen` (synthetic E0 generator) · `dc-cli` (`dcert` binary, experiment harnesses, tests) · `examples/` · `scripts/`.
The legacy `dcert check`, `gen` and `bench` subcommands (E0/E1 pipeline) remain; run `dcert --help`.
