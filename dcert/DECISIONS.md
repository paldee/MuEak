# dcert decisions log (append-only; entries are dated and written BEFORE the run they govern)

## 2026-11-18 D-01 Stack
- DuckDB through `duckdb` (feature `bundled`, pinned `=1.20000.2`) is the single execution engine: it reads CSV, Parquet and DuckDB tables, does the
  witness join and runs registered queries. The separate `arrow` / `parquet` crates are NOT used: DuckDB reads/writes Parquet natively and every
  numeric comparison is done on exact scaled integers fetched from DuckDB, so there is nothing for arrow kernels to do at MVP scale (M4 may revisit).
- Workspace crates differ from PRODUCT_PLAN section 3 (fewer, coarser): `dc-core` (transform algebra, verdict schema, SQL emission),
  `dc-io` (DuckDB session, sources, key discovery/validity, witness fetch), `dc-engine` (propose + certify + replay + envelope + mixed-regime in one
  crate, because they share the candidate/evidence structures; split later if M2 needs it), `dc-gen` (E0 generator with overlap window and the drift
  injections, in Rust; the Python generator is not reused because the numpy streams cannot be reproduced bit-for-bit and Rust-only keeps `cargo test`
  self-contained), `dc-cli` (the `dcert` binary). `dc-sketch` / `dc-report` / `dc-bench` are M2+ and not created.
- No external RNG crate: a 40-line xoshiro256** + Box-Muller in `dc-gen` (the E0 distributions are reproduced; the streams differ from numpy).
- Build time of the bundled DuckDB is recorded in README (decision: keep bundled; fallback to arrow/parquet not needed if the build succeeds).
- All heavy commands: `nice -n 15 flock /home/user/research/cpucompute.lock cargo ... -j 2`; tests and scripts use `--release` so the one
  DuckDB build is reused.

## 2026-11-18 D-02 Scenario definitions (fixed BEFORE any M1 run; not to be tuned after seeing results)
Feed: reference R = gen(seed) N=60000 rows, order_id 1..60000. New batch N = overlap window (the LAST 12000 rows of R, genuinely repeated facts,
same order_id) + 48000 fresh rows (gen(seed+1000), order_id 60001..108000). Drift is applied to the whole new batch (witness and fresh rows) unless
stated. Truth = the same new batch without drift. Seeds 1..5. Registered query Q = the E0 revenue report (E0 PROTOCOL section 3), table name `batch`.
This differs from E0 where batch N was a fresh draw with reused order_id (not witnesses); the change is the one PRODUCT_PLAN section 1 asks for.
H1 (price +8%) is applied to the FRESH rows only (PRODUCT_PLAN: "already-delivered orders are unchanged; the rise lives in new rows"). The variant
where +8% hits every row including re-delivered ones is H1u and is an out-of-algebra/definition-change case that must QUARANTINE (a false quarantine
by the plan's own bookkeeping). H2 adds 18000 resampled rows (30% of 60000) with new order_ids.
Intended decisions, two modes. Mode REPORT (Q = report query, which reads order_date, price, qty, status_code only) and mode ALL (no query given, Q = every column):
| scenario | REPORT | ALL |
|---|---|---|
| D0 clean | PASS | PASS |
| D1 rename price->unit_price (price all NULL) | REPAIR | REPAIR |
| D2 x100 | REPAIR | REPAIR |
| D3 +543 years | REPAIR | REPAIR |
| D4 status recode 1,2,3 -> paid,shipped,cancelled | REPAIR | REPAIR |
| D5 NULL -> sentinel (price -1, coupon 'N/A', width/height -1) | REPAIR | REPAIR |
| D6 width<->height swap | REPAIR (unique matching) | REPAIR |
| D7 drop coupon_code | PASS (flag dropped_not_read) | QUARANTINE |
| D8 rename + x100 | REPAIR | REPAIR |
| D9 gross->net x0.93 | QUARANTINE (diagnosis: uniform factor 93/100) | QUARANTINE |
| H1 price +8% on fresh rows | PASS | PASS |
| H2 +30% volume | PASS | PASS |
Extra out-of-algebra / envelope cases (reported separately, not part of the 12): O1 price^1.1 (QUARANTINE), O2 x100 on status_code=3 rows only (QUARANTINE),
O3 row-dependent tax factor in {1.00,1.05,1.07} (QUARANTINE), O4 mixed regime: x100 on fresh rows only (QUARANTINE via the mixed-regime check), H1u (QUARANTINE),
RV0 D0 + 1% natural revisions of price/qty on witnesses, no history (QUARANTINE: rho+=0), RV1 same with history (PASS), RV2 D2 + 1% revisions with history (REPAIR).
Hard rule: wrong repair (REPAIR whose repaired view does not reproduce the truth report exactly) must be 0.

## 2026-11-18 D-03 Thresholds fixed in advance
- m_min = 100 informative witness pairs; min per-code support 3 (recode) ; categorical recode only for reference domains <= 64 codes.
- rho+ default 0 (no history); with history: one-sided Clopper-Pearson 95% upper bound of the pooled identity-conflict rate per column.
- Numeric exact tolerance 0 (scaled-integer equality at 1e-6); non-vocabulary diagnostic fits use half the new column's decimal quantum.
- Scale vocabulary (repairable): 10^k, k in [-6,6]\{0}. Year-offset vocabulary: +543, -543. Anything else that fits is diagnostic only -> QUARANTINE.
- Mixed-regime v0 (non-witness vs witness rows inside N): numeric median ratio outside [1/3, 3]; date median year differs by >= 2 ; categorical: >5% of non-witness values outside the witness domain. Deliberately coarse (M2 hardens it).
- Exactness: replay compares DECIMAL(24,6) normalised views; DOUBLE query outputs (e.g. avg) are compared after rounding to 12 significant digits (logged limitation).
- Replay runs on witnesses minus the rows that conflict under the hypothesis (natural revisions), count reported.
- Not implemented in M1 (algebra gaps, stated): seconds/time-zone offsets, day-month order, non-power-of-ten units (e.g. 2.54), TIMESTAMP columns (treated as text, identity only), Postgres adapter.

## 2026-11-18 D-04 Envelope acceptance rule and ambiguity signature (written before any run)
- Natural-mutation allowance: with envelope rho+ (history Clopper-Pearson 95% upper bound, or `--rho-plus`), a hypothesis is "consistent" when its
  conflicts on the held-out half AND on all witnesses are <= the smallest `a` with P(Bin(m, rho+) > a) <= 0.01. Reason: a bare floor(rho+ * m) would
  reject about a quarter of clean batches purely from sampling noise of the batch itself (rho+ is estimated from a different batch). rho+ = 0 -> no tolerance.
- Fit/certify split: candidates are fitted on even-indexed witnesses (sorted by key); decisions use the odd-indexed (held-out) half and also require the all-rows count to pass.
- Uniqueness modulo Q for ambiguous hypotheses is judged by running the registered queries on the repaired view over the WHOLE new delivery (not just
  witnesses): alternatives that agree on every witness but differ on other rows are not Q-equivalent.
- Ambiguity tests (two new columns carrying the old price; copy identical vs. copy different on fresh rows; query not reading the column) are extra unit/integration tests, not part of the 12 x 5 matrix.

## 2026-11-18 D-05 First full M1 run, and one message-only change
First run of the pre-registered matrix (code at commit 1a26df4): 200/200 episodes (20 scenarios x 5 seeds x 2 modes, incl. extras) gave the intended decision, 0 wrong repairs,
every REPAIR reproduced the truth table and truth report exactly. No scenario or threshold was changed after seeing results. One post-run change: for a column absent from
the new delivery the diagnosis text now says "dropped" instead of printing a meaningless best-partial recode (message only; decisions unchanged, matrix re-run below).

## 2026-11-18 D-06 E1 preparation (code only; nothing scored was run; design in ../PREREG_E1_DRAFT.md)
- Engine additions, all default-off so the M1 matrix is unchanged (m0/m1/m1_ambiguity tests re-run green): `Options.ablate` (no_envelope / no_coverage / no_uniqueness / no_replay),
  `check_ex` (adds an EVALUATION-ONLY view of the column-level REPAIR decisions, built even when another column quarantines the batch), precomputed `{"rho_plus": {...}}` history files,
  `dc-engine/src/naive.rs` (naive explainer baseline, tau = 0.05).
- Harness: `dc-cli/src/e1/*` + binary `dcert-e1` (run / score / plan / params / hashes / tlc-schema / selftest). The runner needs results/e1/APPROVED_e1 (exit 4), a FROZEN prereg and matching params/code/data hashes (exit 5).
- Found on SYNTHETIC data while testing (injector artefacts, not algorithm results): +543 years is not invertible on 29 February (those rows are excluded in D3 episodes); the synthetic `_grp` must not correlate with the bucket.
- Data prep scripts: `scripts/e1_prep_off.py` (HF range reads, derived Parquet), `scripts/e1_fetch_tlc.py`. Probe of the real OFF schema used `--limit 20000` only to check that the SQL runs.

## 2026-11-18 D-07 Fable review of the E1 prereg: must-fixes applied, status THRESHOLD-LOCKED (written BEFORE any download or scored run; review in ../reviews/FABLE_E1_REVIEW_2026-11-18.md)
No engine file was touched (`dc-engine`, `dc-core`, `dc-io`, `dc-gen` unchanged, so the M1 matrix is unaffected). Changes are in `dc-cli/src/e1/{mod,eval,runner,score}.rs`, `bin/dcert_e1.rs`,
`tests/e1_synth.rs`, `scripts/run_e1.sh` (comment) and the prereg. Each change makes E1 harder to pass or closes a hole; none relaxes a plan threshold.
- R-01 KILL-5 was `|coverage gap| <= 5` (a naive explainer covering MORE than dcert by > 5 points with 0 wrong repairs would have escaped): now one-sided `cov_naive >= cov_dcert - 5`.
  Naive "safe" = the same events that kill dcert: 0 in-algebra wrong repairs, 0 unexcused repairs on null columns, O1-O4 repaired <= 1%. D9 repairs and silent O4 passes are NOT counted against
  the naive explainer (it does both by construction; counting them would make KILL-5 untriggerable). Scope label when it fails only on injected out-of-algebra families.
- R-02 KILL-4 also fires on any REPAIR of a D7/D9 target (the scorer ignored them); KILL-1 also covers REPAIRs of non-target columns inside injection episodes (were "secondary", not killing).
- R-03 second naive arm tau = 0.01 (`NAIVE_TAU_SENS`), recorded as `naive_t01` in every injection and null record; KILL-5 fires if either arm satisfies it.
- R-04 full-width arm: phase `full`, job id `full|<spec id>`, kind `inj_full`, all 141 specs of seed 1 on all 33 columns; KILL-1/2/4/6 count it. (The 13-column panel can omit the confusable column.)
- R-05 KILL-6: like-for-like clause on the E0 feed (dcert PASS on any of `E0_REPORT_WRONG` = the 6 E0 drift types with a wrong report; best suite 1/9, dcert must be 0/9); OFF silent rates use the
  Q-read denominator (unread columns cannot be silent-wrong and diluted the rate).
- R-06 reporting: clustered coverage (unit covered only if every seed is), clustered false quarantine (column counted if any seed quarantines), batch-level coverage, per-target m/informative/conflicts/rho+;
  PASS-1 needs >= 200 non-no-op in-algebra positives; new validity control: each null episode has >= 0.5% witnesses with changed last_modified_t.
- R-07 KILL-1 adjudication is a mechanical rule (untouched-record test + dated public source) executed by an independent fresh-context agent over all 33 columns; default no excuse (prereg section 5).
- R-08 the CPU cap is cumulative over resumed invocations (sum of job_secs in the jsonl); projection weights: ablation job 3, full-width job 5; phase order e0, null, inj, full, abl.
- Not changed, on purpose: no cap on rho+ (a reviewer-added clause would shield the contract from the failure E1 tests); injection column list; thresholds of the plan; engine.
- Known limits, stated not fixed: injection columns exclude the scan counters (they appear only as null/context columns); the naive explainer has no minimum-support rule (that is the definition of the baseline;
  the `no_coverage` ablation isolates the clause); one upstream pair, 5 seeds = 5 subsamples.
- R-09 budget (measured on SYNTHETIC panels of the real shape, 77k-row bucket, dense columns; no real data): primary injection job ~7 s (dcert 4 s + shared naive fit 3 s), full-width ~35 s,
  ablation ~18 s, null episode ~270 s. The draft's estimate (1-3 s per job) came from 2k-row buckets; the draft design was ~4.2 h serial against the 7,200 s cap and would have ended at exit 6.
  Fix: `--shard k/n` (4 shard processes under ONE lock holder, own jsonl + work dir each; finished ids are read from all `episodes*.jsonl`, `score` merges them), the two naive arms share one fit
  (`naive_check_multi`; `dc-engine/src/naive.rs` is the baseline, not the engine under test: `naive_check` results unchanged), `ABLATION_SEEDS` 3 -> 1 (descriptive arm), ablation episode dirs
  prefixed `abl_`, `write_q` no longer rewrites an identical file. Expected: ~14,000 s serial, ~60 min wall with 4 shards. Cap stays 7,200 s (per shard = wall).
- R-10 `scripts/e1_build_prereg.py --freeze` refuses unless the text starts with FROZEN and the three OFF data hashes are filled; it records the sha256 of PREREG_E1_DRAFT.md (`doc_sha256`).
- Tests after the edits (synthetic only, under cpucompute.lock, cargo -j 2): `cargo test --release --workspace` = 46 passed (7 scorer unit, 10 e1_synth, 4 m0, 20 m1, 3 m1_ambiguity, 2 stats);
  `dcert-e1 run` and `scripts/run_e1.sh` without APPROVED_e1 -> exit 4 (checked); DRAFT / THRESHOLD-LOCKED status, params or hash mismatch -> exit 5 (test `gates_refuse_...`).
- Status: prereg THRESHOLD-LOCKED (not FROZEN). No data downloaded, nothing scored, no APPROVED file created.

## D-08 (2026-11-19) DEVIATION E1-D1 — harness path bug, before any episode
The first E1 launch (prereg FROZEN 85bab15) stopped at its first job on all 4 shards: `ensure_history` wrote the calibration list with relative paths
and `load_history` resolves relative entries against the list file's directory, so the path was doubled (`results/e1/work/s0of4/results/e1/work/s0of4/...`).
The runner logged "0 done" at start on every shard; the four episodes.s<k>of4.jsonl files had 3.8-4.3 kB each when stopped and were deleted UNREAD by the orchestrator (contents never opened; the restart recomputes every episode from scratch). No verdict was written and no outcome was seen. Fix: the list now holds canonical absolute paths (eval.rs, one line). Design, data, thresholds,
injections, baselines and scoring unchanged. Selftest (synthetic, relative work dir) passes. prereg_e1.json code_sha256 for eval.rs updated and the
deviation named in its status. Failed logs kept in results/e1/failed_2026-11-19_E1-D1/; empty episode files and the partial work dir removed so the run starts clean.

## D-09 (2026-11-19) dcert-A, E2-A and MEAS-A built (option A of PLAN_A); nothing scored
- `dc-engine/src/dcert_a.rs` (best-fit + 9 named refusal classes, each a pure unit-tested detector), `audit.rs` (U1/U1r/U2, kinds, CP CIs), `report.rs`; CLI `dcert check-a` (JSON + Markdown + repair.sql).
- `naive.rs`, `pipeline.rs` untouched (E1 arms identical). Candidate loop copied into `dcert_a::column_cands` (pinned by test `scale_is_repaired_exactly_and_agrees_with_naive`).
- Hunt findings applied before freeze: class NEAR_CONSTANT_TARGET (+ ROR 400-row fixture), witness micro-units widened i64 -> i128 (naive arm no longer crashes on |v| > 9e12; test `no_int64_overflow_on_huge_values`). Non-finite doubles now map to NULL.
- E2-A harness `dc-cli/src/e2a/*` + `dcert-e2a` (gated: exit 4/5/6/42), scorer v2 (`arms::wrong_v2`, fixtures `tests/fixtures/e1_half_swaps.json`), frontier with real-revised-row amplification from m2 -> m1.
- MEAS-A `dc-cli/src/meas/mod.rs` + `dcert-meas`; no pair involves H (test). Preregs: PREREG_E2A_DRAFT.md / prereg_e2a.json, PREREG_MEAS_A_DRAFT.md / prereg_meas_a.json (DRAFT; hashes by scripts/a_build_prereg.py).
- Not implemented (declared): Q-effect of undeclared changes in the audit; mixed-regime check for categorical columns.

## D-10 (2026-11-19) Fable review of the E2-A and MEAS-A preregs: FREEZE-AFTER-FIXES (reviews/FABLE_E2A_MEASA_REVIEW_2026-11-19.md); nothing scored
- F1 budget: cap 2,550 s per shard (4 shards = 2.83 CPU-h; owner rule 3 h). Synthetic timing at real size (750,000 rows): primary 9.0 s, full-width 42 s, ablation 6.8 s, frontier 0.85 s, null 115 s.
  Plan trimmed before any data: primary seeds 1-4 (564 jobs), full-width and ablation = first 4 specs per family of seed 1 (48). Weights full 5, abl 1, frontier 0.2, null 30.
- F2 A5: fires also with < 5 wrong repairs by naive+guards, or retained coverage < 0.80 where no baseline is wrong. F5: instrument check, label INSTRUMENT-INVALID (exit 7).
- F3/G3 blind samples: one taxonomy + order of application in `audit.rs`, integer categories shown as `IntCategory`; MEAS-A sample written once, refused after an adjudication exists.
- F4/G1 `AuditCfg::stat_fields` (scans_n, unique_scans_n): reported per field, excluded from all totals, positivity and samples. G5 base rates (`unedited_updated_t_moved`, `unedited_rev_moved`).
- G2 strong form needs >= 200 U2 cells in a positive pair other than a -> b. G4 pair validity (both version fields, >= 100,000 unedited records), label INVALID-PAIR. G6 SUPPORTED-RECURRENT / -SPORADIC.
- F9 `a_build_prereg.py`: hashes every compiled source for both experiments, `--status`, `doc_sha256` at the freeze.
- Tests (synthetic, cpucompute.lock, cargo -j 2): `cargo test --release --workspace` = 109 passed (18 dc-cli unit, 10 e1_synth, 10 e2a_synth, 4 m0, 20 m1, 3 m1_ambiguity, 10 meas_synth, 17 dc-engine unit, 17 dcert_a).
- Declared, not changed: PASS needs the rival test too (stricter than PLAN_A); no categorical mixed-regime check; no query-effect audit; frontier amplification = random cross-product row replacement.

## D-11 (2026-11-19) DEVIATION E2A-D1 — per-shard budget cap raised 2,550 -> 3,000 s (owner-approved); design unchanged, nothing scored
- What happened: the first E2-A launch (prereg FROZEN b32c819, owner APPROVED_e2a present) ran each shard's first 40 injection jobs and exited 6 on all shards at the pre-registered projection
  ("OVER BUDGET: projected 2730 s > cap 2550", results/a/e2a/run.stdout). The runner stopped, no verdict was written, nothing was scored.
- Owner decision 2026-11-19: raise the per-shard cap to 3,000 s (4 x 3,000 s = 12,000 s = 3.33 CPU-h, owner-approved above the 3 h rule). Design, plan (564 primary, 48 full, 48 abl, 1,125 frontier, 5 null, 1 audit),
  projection weights, thresholds, injections, baselines and scoring are unchanged. Change: `CAP_SECS` in `dc-cli/src/e2a/mod.rs`, the budget line of PREREG_E2A_DRAFT.md section 9, `prereg_e2a.json` budget block; code and doc sha256 rebuilt with
  `scripts/a_build_prereg.py e2a --status 'FROZEN ... E2A-D1 ...'`; status stays FROZEN with the deviation named.
- Partial files: the episodes.s<k>of4.jsonl written during the projection (40 jobs per shard), audit/blind-sample files and work/ were NOT opened by anyone (only the runner's own log lines were read). The runner resumes: job id is the resume key (done jobs are skipped)
  and cumulative job_secs from the files counts against the cap, so the relaunch continues from them (no clean start, nothing archived or deleted). The projection re-fires after another 40 injection jobs per shard, now against 3,000 s.
- Also changed: the budget assertion in tests/e2a_synth.rs (<= 12_000). Checks: workspace tests all pass (synthetic); without approval the runner exits 4 (scratch results dir; real APPROVED_e2a untouched); code and doc sha256 in the JSON match the files.

## D-12 (2026-11-19) DEVIATION E2A-D2 — dcert-A candidate/rival SQL made type-safe (TRY_CAST); design unchanged, nothing scored
- What happened: after E2A-D1 the relaunch stopped on all shards with `dcert-e2a error: job frontier|...: SQL failed: ... Conversion Error` (run.s0..s3.log, only log lines read), e.g. `CAST("nova_group" AS INTEGER) IS DISTINCT FROM CAST("code" AS INTEGER)` with barcode '0072940146100' (> INT32) and `CASE WHEN "nutriscore_grade"='unknown' THEN NULL ELSE CAST("nutriscore_grade" AS BIGINT) END` ('c' is not a number). One failing candidate aborted the whole job.
- Root cause: `Transform::inverse_expr` (dc-core/transform.rs) builds the rival test `batch_difference` (and the `median_stats` magnitude query) with plain CAST, so a candidate pair whose columns have incompatible types raised an error instead of being a mismatch.
- Fix: `inverse_expr_try` in `dc-engine/src/dcert_a.rs` = the same expression with TRY_CAST everywhere (also `TRY_CAST(.. AS DOUBLE)` in median_stats); `repair_expr` uses it. Non-convertible values become NULL, i.e. mismatches/unusable. `transform.rs`, `naive.rs`, `pipeline.rs`, `replay.rs` (hashed by the frozen E1 prereg) are NOT edited.
- Naive arms: `naive.rs`/`pipeline.rs` contain CAST(.. AS DOUBLE/DATE/VARCHAR) on witness columns of the same column, not cross-column candidate pairs; the failing statements came from the dcert-A path only, no E2-A-only copy exists or was needed. `replay.rs::view_sql` (repair view, E1-hashed) still uses CAST via `inverse_expr`; it was not on the failing path (it runs only for columns already decided Repair, whose candidate type-matched on witnesses). If a later job crashes there it is a new deviation.
- Why completed jobs are unaffected: TRY_CAST(x AS T) = CAST(x AS T) whenever the cast succeeds, and returns NULL only where CAST raised. A job that completed raised no conversion error, so every cast in it succeeded and every SQL result is identical; the crashed jobs wrote no record. The test `mixed_types_agree_with_plain_cast_when_everything_converts` checks that the expressions differ only by TRY_ and agree on data.
- Tests added (dc-engine unit): `string_barcode_vs_integer_column_is_not_an_error`, `unknown_sentinel_grades_are_mismatches_not_errors`, `mixed_types_agree_with_plain_cast_when_everything_converts`. Workspace tests all pass (synthetic).
- Prereg: PREREG_E2A_DRAFT.md deviation note, `prereg_e2a.json` rebuilt with `scripts/a_build_prereg.py e2a --status 'FROZEN ... E2A-D1 ... E2A-D2 ...'` (status stays FROZEN). Episode/holdout/audit files were not opened. Resume semantics as in D-11.
