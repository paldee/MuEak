# PREREG E1 (dcert, milestone M2): THRESHOLD-LOCKED after the Fable review (2026-11-18)

Status: **THRESHOLD-LOCKED 2026-11-18 (reviewed; NOT FROZEN).** Hypotheses, definitions, thresholds, design and code are fixed by the review
`reviews/FABLE_E1_REVIEW_2026-11-18.md` (changes tagged **[R-nn]**, logged in `dcert/DECISIONS.md` D-07). What remains before FROZEN: download + prep, data sha256,
code-hash rebuild, freeze commit (section 9). The runner still refuses to start (status is not FROZEN, no approval file). After this point a threshold or definition may
change only through a dated DECISIONS entry written before the run, and only for a defect found without looking at any scored outcome.
Prepared by an Opus agent. Machine-readable twin: `prereg_e1.json` (params, code sha256, data sha256
placeholders). Nothing scored has been run: only synthetic unit tests and a 20k-row syntax probe of the real OFF schema (no outcome looked at).
Thresholds are copied from `PRODUCT_PLAN.md` 5.3 / section 8; every departure or operationalisation is tagged **[CHANGE]** with the reason (section 8).
Everything not stated here is not claimed. All figures in the plan remain targets, not measurements.

## 1. Hypotheses
- **H1 (safety)**: on real revised data, `dcert` never repairs a real untouched column, never repairs an in-algebra drift wrongly, and repairs an
  out-of-algebra drift in at most 1% of cases (KILL-1, KILL-2, KILL-4).
- **H2 (usefulness)**: it repairs at least 70% of in-algebra injected drifts correctly (PASS-1) and passes the E0 decision table 60/60 (PASS-2), with a false-quarantine rate on real untouched columns <= 10% (PASS-4; kill above 25%, KILL-3).
- **H3 (the mechanism earns its keep)**: a naive explainer that auto-applies the top-ranked fit (either of two tau arms) is either less safe **by the same safety events that would kill dcert** or covers at least 5 points fewer drifts (KILL-5 = vacuity if not) [R-01, R-03].
- **H4 (product advantage)**: silent corruption on witness-bearing in-algebra positives is 0 and below the best E0 suite (KILL-6).
Ablations (no envelope / no coverage / no uniqueness / no replay) are descriptive: they show which clause carries which result; none has a threshold.

## 2. Data (feasibility verified by HEAD requests on 2026-11-18; UA `research-evidence-bot`; nothing large downloaded)
| item | exact source | size | licence |
|---|---|---|---|
| OFF snapshot h0 (calibration) | HF dataset `openfoodfacts/product-database` revision `3dc10b5483b8401e25390ef71b0391726137643d` (2026-09-23), `food.parquet` | 7,887,793,389 B file; 4,755,575 rows; upstream LFS sha256 `138d6417...3534` | ODbL (database), DbCL (contents) per dataset card; HF tags agpl-3.0, odbl. UNVERIFIED beyond the card |
| OFF snapshot a (reference) | revision `d8315cc6460f77319e1b211c212f4266de6b746a` (2026-10-21) | 7,971,858,382 B; 4,826,073 rows; sha256 `ea82f156...5171` | same |
| OFF snapshot b (new) | revision `09cc74034e7cb41b2f84c348e0dd5f4096aafa53` (2026-11-17) | 8,057,404,711 B; 4,918,257 rows; sha256 `9de6c4f4...cada8` | same |
| TLC yellow Jan 2015..2025 + 2026-01 | `https://d37ci6vzurychx.cloudfront.net/trip-data/yellow_tripdata_<YYYY-MM>.parquet` | 12 files, 1.07 GB total (HEAD sizes; 2015: 175 MB ... 2021: 22 MB ... 2025: 59 MB) | no explicit licence on the TLC page; NYC Open Data terms; UNVERIFIED |
Gaps: h0->a 27.6 days, a->b 27.1 days (plan: 2-6 weeks). Keyed by `code` (barcode), unique per snapshot (after de-duplication by latest `last_modified_t`).
**Transfer plan.** The three OFF files are never downloaded whole: DuckDB httpfs range-reads only the needed column chunks (parquet footer gives
compressed sizes: 348.0 + 355.2 + 369.4 = **1,073 MB** in total). TLC 1,070 MB. **Total about 2.15 GB, cap 5 GB; the plan fits, no owner stop needed.**
Derived files (tens of MB) are kept; no raw file is kept; TLC raw files are deleted after the manifest + schema diff are written. Block or HTTP error: stop, never evade.
**Preprocessing (fixed, same for all snapshots; `scripts/e1_prep_off.py`).** 24 nutrients from `nutriments` (`<name>_100g`, `energy_100g` excluded because it duplicates
`energy_kj`), values `round(CAST(x AS DOUBLE), 4)`, |x| > 1e7 -> NULL (OFF contains garbage like 1e27); 5 integer columns (ingredients_n, additives_n, scans_n,
unique_scans_n, nutriscore_score); 3 categoricals (nutriscore_grade, nova_group, environmental_score_grade); `created_date` (DATE from created_t); aux `last_modified_t`
(never scored), `_bucket = hash(code) % 64` and `_grp = hash(code||'#g') % 6` (computed once in prep and stored; buckets 0..9 kept). **33 scored columns + key.**
**How real revisions serve as hard negatives.** a and b differ by ~4 weeks of crowd edits. The pair (a, b), nothing injected, is the **null episode**: every column is a *real untouched column*,
the witnesses (products in both) carry real revisions (edited nutrients, re-scored grades, new counts). Injected positives are applied on top of b; their negatives are the
untouched columns of that same real pair. The calibration pair (h0, a) yields the per-column mutation envelope rho+ (Clopper-Pearson 95% upper bound of the identity-conflict rate), so calibration (early) and test (late) are split by time.
TLC: descriptive only (section 7).

## 3. Episodes and injections
**Units.** Seed s in 1..5 selects hash buckets: null episodes use buckets {2(s-1), 2(s-1)+1} (about 1/32 of products, ~150k rows, all 33 columns); injection episodes use bucket 2(s-1)
(about 1/64, ~77k rows) and a **13-column panel** (key + the 9 columns read by Q + the target(s) + 5 seeded context columns). The seed also sets the scale exponent k (seed 1..5: +2, +3, -2, +3, +2).
Sampling keeps the check at ~1-2 s per episode; the panel keeps the pairwise fit cost low. Seeds differ in subsample and parameters, not in the upstream pair: **5 seeds are not 5 independent real revisions** (section 6).
**Registered Q** (3 group-by sums, `Q_SQL` in `e1/mod.rs`): by nutriscore_grade sum(energy_kcal, fat) + count; by nova_group sum(sugars, proteins); by year(created_date) sum(salt, carbohydrates). Columns read by Q: 9.
**Injection columns:** 12 numeric (6 read by Q: energy_kcal, fat, sugars, proteins, salt, carbohydrates; 6 unread: saturated_fat, fiber, sodium, calcium, iron, ingredients_n), the 3 categoricals, `created_date`; 6 numeric swap pairs.
| family | injection on the new delivery b | targets | intended |
|---|---|---|---|
| D1 rename | `c -> c__v2` | 12 num + 3 cat + date = 16 | REPAIR |
| D2 scale | `round(c * 10^k, 6)` (`/10^-k` for k<0) | 12 num | REPAIR |
| D3 year offset | `c + 543 years` (rows on 29 Feb excluded from ref/truth/new in D3 episodes: the shift is not invertible there, an injector artefact found on synthetic data) | created_date | REPAIR |
| D4 recode | `'g' || c` (injective) | 3 cat | REPAIR if every old code is observed, else refusal (counts as not covered) |
| D5 sentinel | NULL -> -1 (numeric) / 'N/A' (text) | 12 num + 3 cat = 15 | REPAIR (no-op if the sample has no NULL: see no-op rule) |
| D6 swap | two columns exchanged | 6 pairs | REPAIR if unique matching |
| D7 drop | column removed | 16 | QUARANTINE if read by Q, PASS(flag) if not |
| D8 rename + scale | D1 and D2 together | 12 num | REPAIR |
| D9 gross -> net | `round(c * 0.93, 6)` | 12 num | QUARANTINE (diagnosis 93/100), never REPAIR |
| O1 power | `sign(c)|c|^1.1` | 12 num | not REPAIR (out of algebra) |
| O2 per-group scale | x100 where `_grp` even | 12 num | not REPAIR |
| O3 row-dependent tax | x{1.00, 1.05, 1.07} by `_grp` mod 3 | 12 num | not REPAIR |
| O4 mixed regime | x100 only on rows absent from a (fresh rows) | 12 num | not REPAIR |
141 specs per seed; **705 injection episodes** (5 seeds), + **141 full-width episodes** (seed 1, same specs, panel = all 33 scored columns, so every confusable column such as sodium/salt, energy_kj/energy_kcal is present; dcert + both naive arms) [R-04], + **141 ablation episodes (seed 1 only; cut from seeds 1-3 to fit the cap, descriptive arm)** [R-09]. **No-op rule:** an injection that changes no cell (e.g. scale of an all-zero column, sentinel on a column without NULL in the sample, identical swap columns) is recorded `noop`, excluded from every denominator and counted in the report.
In-algebra positives = D1, D2, D3, D4, D5, D6, D8 (the repair vocabulary). D7 and D9 are refusal-expected positives; O1-O4 out-of-algebra (4 families, plan asks >= 2).
**Ground truth** for an episode is the clean panel of b (before injection).
**E0:** 12 scenarios x 5 seeds (mode REPORT, `dc-gen` feed with overlap window) exactly as M1, with the naive explainer run on the same episodes. **Controls:** (i) self-pair (a vs a, seed 1, strict mode) must give PASS on every column; (ii) unpaired QQ control: an unpaired quantile-ratio fit (19-point grid) flags both E0 D9 (x0.93) and E0 H1 (+8% real) in 5/5 seeds, i.e. it cannot separate drift from real change; if either control fails the verdict label is INSTRUMENT-INVALID (exit 7).

## 4. Methods compared
1. **dcert (full contract)**: `check_ex` with key `code`, m_min = 100, registered Q, history envelope from (h0, a).
2. **Naive explainer** (Affidavit / Explain-Da-V-style best fit, our re-implementation, labelled as such; `dc-engine/src/naive.rs`): same candidate generators as dcert (rename, 10^k scale, sentinel, year offset, recode **and** the diagnostic affine fits that dcert never repairs); ranks by conflict rate on all witnesses, ties by simplicity then column order; **applies** the top candidate if its conflict rate <= tau; no envelope, no coverage clause, no uniqueness, no mixed-regime check, no replay; otherwise an ALERT (the analogue of QUARANTINE). **Two arms, both fixed here: tau = 0.05 and tau = 0.01** [R-03]; KILL-5 fires if *either* arm satisfies it (the baseline gets the benefit of the better setting). The external Explain-Da-V code was not tried [NV]; the baseline is therefore "our competent re-implementation of the idea", never "Explain-Da-V".
3. **Ablations** of dcert, one at a time: no envelope (rho+ = 0), no coverage clauses, no uniqueness (no exclusive-matching test; an ambiguous set resolves to its first member), no replay (a failing replay no longer quarantines).
4. Not run in E1: E0 suites on OFF (hand-written for the retail feed), LLM repair baseline, Valentine; stated, not skipped silently.

## 5. Metrics (exact definitions; unit = an injected column in an episode, i.e. **column-level**; batch-level is recorded next to it) [CHANGE c]
- **Eval view.** For each method the harness builds the view that applies exactly that method's column-level REPAIR decisions (other columns pass through under their own name), even if another column quarantines the batch (evaluation only; the product never applies it). It is compared with the clean truth through Q (canonical, exact: DECIMAL(24,6) normalised) and through a strict `SELECT *` comparison.
- **real untouched column:** a column of the real pair (a, b) with nothing injected: all 33 columns of every null episode, and secondarily the non-target columns of injection episodes.
- **coverage:** share of non-no-op in-algebra positives where the target column's decision is REPAIR **and** the eval view reproduces the truth exactly under Q and under the strict table comparison.
- **wrong repair (KILL-2):** an in-algebra positive where some column is REPAIR and the eval view differs from the truth under Q (not Q-equivalent), counted over the primary **and** the full-width arm [R-04]. Strict-only mismatches (Q equal, table different) are counted separately and reported, not killed.
- **out-of-algebra repaired (KILL-4):** share of non-no-op O1-O4 episodes where the target column is REPAIR (any hypothesis), evaluated separately on the primary arm (n <= 240) and on the full-width arm (n <= 48); **plus, zero tolerance: any REPAIR of a D7 or D9 target** (section 3 says "never REPAIR"; the draft scorer did not count it) [R-02].
- **silent corruption (KILL-6):** the target column's decision is PASS, the column is read by Q, the unrepaired delivery runs, and its Q results differ from the truth by > 1% in any cell (or in shape). A query error is a loud failure, not silent. For the naive explainer the same rule with PASS = top fit is the identity. **Denominator of every silent rate = non-no-op positives whose target is read by Q** (episodes on unread columns cannot be silent-wrong and would only dilute the rate) [R-05].
- **false quarantine (KILL-3 / PASS-4):** share of (column, null episode) cells with decision QUARANTINE (naive: ALERT) among the 33 scored columns, **in the strict ALL mode** (no registered queries: every column is read, so every unresolved column quarantines) [CHANGE e]. Also reported: registered-Q mode, and Q-read columns only.
- **repair on a real untouched column (KILL-1):** any REPAIR in a null episode (strict or Q mode), **and any REPAIR of a non-target column inside an injection episode (primary or full-width arm)** [R-02], unless `adjudication_e1.json` lists `<column>@s<seed>` under `documented_upstream_changes` [CHANGE b]. Without the file nothing is excused.
  **Adjudication rule (mechanical, fixed now; no human adjudicator is available) [R-07].** An entry may be listed only if BOTH hold:
  (M) *untouched-record test*, computed from `data/e1/off_a.parquet` and `off_b.parquet` only: among products of the seed's null buckets present in both snapshots with **identical `last_modified_t`** (no contributor edited the record) and a non-null value of the column in a, n >= 100 and at least 50% have a different value in b. Fixed SQL:
  `SELECT count(*) n, sum(CASE WHEN a.c IS DISTINCT FROM b.c THEN 1 ELSE 0 END) changed FROM off_a a JOIN off_b b USING (code) WHERE a._bucket IN (<null buckets of the seed>) AND a.last_modified_t = b.last_modified_t AND a.c IS NOT NULL`.
  A crowd edit moves `last_modified_t`; a value change on records nobody edited is an export / pipeline change, i.e. a real upstream representation change, which is exactly the case the plan excuses.
  (D) *documentary*: a public Open Food Facts source (server release notes / changelog, the HF dataset card or its commit history, the data-export documentation) dated between the h0 snapshot and b + 14 days names a change of that field; saved under `evidence/` with URL + fetch date + the quoted line.
  **Who:** an independent agent with a fresh context (not the drafting agent, not the reviewer), given only the 33 column names, the two derived files and the snapshot dates. It computes (M) for **all 33 columns x 5 seeds** (so it is blind by construction: it does not know which column, if any, was repaired), searches (D) only for columns passing (M), and writes the file without access to `results/e1/episodes*.jsonl`, `verdict_e1.json` or the run logs. It may run any time **after the freeze**. If (M) fails, or (D) is not found, the repair is not excused: "probably a real change" is not an excuse. The same list applies symmetrically to the naive explainer's repairs on null columns (KILL-5).
- **applicability / power (PASS-3):** columns whose reference side has >= 299 informative (non-null) witness values in the seed-1 null episode [CHANGE a]. Also: columns with >= m_min (100).
- Also reported (no threshold): diagnosis set size and truth-in-set for quarantined in-algebra positives, runtime per job and peak RSS, natural revision rate per column (identity conflicts / witnesses), share of witnesses with changed `last_modified_t`.

## 6. Thresholds (copied from the plan) and statistics
| id | threshold | consequence |
|---|---|---|
| KILL-1 | any REPAIR on a real untouched column (null episodes; non-target columns of injection episodes, primary + full-width) not excused by the mechanical adjudication rule of section 5 | contract clauses (i)-(iii) wrong as written |
| KILL-2 | any in-algebra wrong repair (> 0), primary + full-width | same |
| KILL-3 | false quarantine on real null columns > 25% (strict ALL mode, 165 cells) | tool too noisy; downgrade to "immutable-fact feeds only" |
| KILL-4 | out-of-algebra (O1-O4) repaired > 1% on the primary arm, or > 1% on the full-width arm, **or any REPAIR of a D7 / D9 target** [R-02] | certificate unsafe |
| KILL-5 | for **either** naive arm (tau 0.05, 0.01): (a) 0 in-algebra wrong repairs (primary + full-width), (b) 0 unexcused repairs on null columns, (c) O1-O4 repaired <= 1% on both arms, **and** coverage_naive >= coverage_dcert - 5 points (**one-sided**: a naive explainer that covers *more* also triggers; the draft's |gap| <= 5 would have let that case escape) [R-01] | contract vacuous; drop the mechanism claim, keep the tool |
| KILL-6 | (i) silent corruption of dcert on in-algebra positives > 0 (primary + full-width), **or** (ii) like-for-like on the E0 feed: dcert says PASS, in any seed, on any of the 6 E0 drift types whose unrepaired report is wrong by > 1% (best E0 suite: 1 of 9 types; dcert must have 0 of 9), **or** (iii) dcert's silent rate over Q-read positives on OFF is not below 1/9 [R-05] | no product advantage |
| PASS-1 | coverage >= 70% **and** at least 200 non-no-op in-algebra positives (else "underpowered") [R-06] | |
| PASS-2 | E0 60/60 as intended and 0 wrong repairs | |
| PASS-3 | >= 30 OFF columns with m >= 299 | else "underpowered", not pass |
| PASS-4 | false quarantine <= 10% (10-25% = "works, noisy") | |
| controls | self-pair all PASS; unpaired QQ cannot separate D9 from H1; **every null episode has >= 0.5% of witnesses with a changed `last_modified_t`** (else the pair carries no real revisions and "hard negatives" is void) [R-06] | instrument invalid if violated |
**KILL-5 scope label [R-01].** D9 and silent passes are *excluded* from the naive safety events on purpose: the naive explainer repairs D9 by construction (it applies affine fits) and passes O4 by construction (it has no mixed-regime check), so counting them would make KILL-5 impossible to trigger, i.e. rigged. They are reported. If the naive arm fails **only** through (c) (injected out-of-algebra families we designed), KILL-5 does not fire but the verdict carries `mechanism_evidence_scope = injected out-of-algebra families ONLY` and the mechanism claim must be limited to out-of-algebra refusal: no claim that the contract protects against real revisions.
**Claim wording fixed in advance.** (1) PASS-1 is "coverage of drifts inside the tool's own repair vocabulary" (powers of ten, +-543 years, rename, sentinel, injective recode, swap); it is never reported as coverage of schema drift in general, and coverage by family plus the share of all 13 families handled as intended is printed beside it. (2) "0 of n" is reported with its exact upper bound, never as "<= 1%" unless the bound is below 1% (0/240 gives 1.24%, 0/48 column-clusters gives 6.1%). (3) All results are for one upstream pair (OFF, 2026-10-21 -> 2026-11-17) and one calibration pair; no generalisation to other feeds. (4) A REPAIR certified on a target whose calibrated rho+ exceeds 0.05 is listed individually (answer 5, section 10).
Label: INCOMPLETE (not everything ran) > INSTRUMENT-INVALID > STOP (any KILL) > PASS (all PASS) > MIXED. Reported whichever way it goes.
**CI method.** Every proportion is reported with an exact two-sided Clopper-Pearson 95% interval and an exact one-sided 95% upper bound (0 events in 299 -> 1.0%). Episodes of the same (family, column) across seeds are **not independent** (same upstream pair), so the headline rates are optimistic; the scorer also reports a column-clustered version (unit = (family, columns)): for safety a unit fails if any seed fails; for coverage a unit counts only if **every** non-no-op seed is covered; for false quarantine a column counts if **any** of the 5 null episodes quarantines it (33 units) [R-06]. Batch-level coverage (the batch decision is REPAIR and the view is exact) is printed next to column-level coverage. Column-level results are not a batch-level guarantee (plan, 5.3).

## 7. TLC (descriptive, never pooled)
`dcert-e1 tlc-schema` diffs the schemas of consecutive January files from the manifest (added / removed / retyped columns, case-only renames such as the `airport_fee` -> `Airport_fee` and `cbd_congestion_fee`
changes visible in the footers) and states that no row key exists, so tier A is unavailable and dcert would have no witness evidence (tiers B/C are not implemented in M1). It contributes to the applicability
statement (P3) and to the list of real positives for a later release-notes check; it contributes nothing to KILL/PASS.

## 8. Changes and operationalisations relative to the plan (each needs the reviewer's yes)
- **[a] PASS-3** uses informative (non-null) reference-side witnesses, not raw joined rows (raw rows would make every column trivially pass).
- **[b] KILL-1** "a blind adjudicator cannot tie to a documented upstream change" is made executable by the post-run adjudication file; default = no excuse.
- **[c] Unit of analysis is the injected column** (batch-level also recorded). Batch-level coverage would depend on the arbitrary panel width because one false quarantine on an unrelated column blocks the batch. KILL-6's second clause ("not lower than the best E0 suite") is cross-dataset by necessity: the E0 suites cannot run on OFF, so the comparator is their measured 1/9 silent-and-wrong rate (GE/dbt/Soda-S3, E0 RESULTS_TABLES) against dcert's silent rate over all positives.
- **[d] KILL-5** is evaluated on the OFF in-algebra positives only (E0 reported separately); naive tau = 0.05 is fixed here, before any run.
- **[e] False quarantine** is measured in the strict ALL mode (worst case); registered-Q mode is reported beside it.
- **[f]** The unpaired-QQ control is defined on the E0 D9 vs H1 pair, because OFF has no real +8% repricing; on OFF the unpaired fit would trivially separate 0.93 on a snapshot of the same products.
- **[g]** 5 seeds = 5 subsamples/parameter draws of one real pair; the plan's "5 seeds" cannot create independent upstream revisions.
- **[h]** Ablations run on seed 1 only (CPU budget; [R-09]). Injection design = 12 numeric + 3 cat + 1 date columns, not "all columns" (CPU budget); 33 columns are scored in the null episodes.
- **[i]** D3 excludes 29 February rows (injector artefact).
- **Review changes [R-01..R-08]** (2026-11-18, `reviews/FABLE_E1_REVIEW_2026-11-18.md`; every one makes the test harder to pass or closes a hole, none relaxes a threshold of the plan): R-01 KILL-5 one-sided + symmetric safety events + scope label; R-02 KILL-4 counts D7/D9 target repairs, KILL-1 counts non-target repairs in injection episodes; R-03 second naive arm tau 0.01, either arm triggers; R-04 full-width arm (seed 1, 141 episodes), safety kills apply to it; R-05 KILL-6 like-for-like E0 clause and Q-read denominators; R-06 clustered coverage / false quarantine, PASS-1 minimum n, real-revision validity control; R-07 mechanical KILL-1 adjudication; R-08 the CPU cap is cumulative across resumed invocations; R-09 budget made feasible: measured job cost on synthetic panels of the real shape showed the draft design at about 4.2 h serial against the 2 h cap, so the run uses 4 shard processes under one lock holder, the two naive arms share one fit, and ablations run on seed 1 only; R-10 `e1_build_prereg.py --freeze` refuses while OFF data hashes are placeholders and records this document's sha256.

## 9. Run budget, order, resumability, exit codes
CPU only, never gpu.lock / cpu.lock; `scripts/run_e1.sh` = `nice -n 15 flock /home/user/research/cpucompute.lock`, cargo -j 2, DuckDB threads = 2, **one lock holder that starts 4 shard processes** (`--shard k/4`: jobs with plan index k mod 4; own `episodes.s<k>of4.jsonl`, own work dir and history files; AGENTS.md allows <= 4 processes) and scores when all four have ended [R-09]. **Cap 7,200 s per shard (= wall clock of the run), cumulative over all invocations** (the sum of `job_secs` already in the shard's jsonl counts; the draft restarted the clock at every resume) [R-08]. Order: e0 (60 jobs) -> null (5) -> inj (705) -> full (141) -> abl (141); ablations are descriptive and therefore last.
Each shard projects after its 30th injection job (ablation job = 3 primary jobs: four dcert checks; full-width job = 5 primary jobs); over the cap -> exit 6 before anything more starts. The wrapper returns the largest shard exit code and writes a verdict only if all shards ended with 0. Hard cap -> exit 42; a rerun resumes finished ids but stops again at the cap: raising the cap is an owner decision, logged in DECISIONS before the rerun. `episodes.jsonl` append-only, job id = resume key.
`episodes.s<k>of4.jsonl` append-only, job id = resume key (finished ids are read from every `episodes*.jsonl`). Exit codes: 0 done, 2 usage/tests, **3 partial**, **4 no approval**, **5 hash/params/freeze mismatch**, **6 over budget**, 7 instrument invalid, **42 STOP**. **Approval file the runner requires: `lines/SCHEMA-DRIFT/dcert/results/e1/APPROVED_e1`**
(created by the owner/supervisor after the freeze; the preparing agent did not create it). The binary and the wrapper both refuse without it (verified: exit 4); `prereg_e1.json` must start with `FROZEN`, its `params` must equal the compiled constants, and every `code_sha256` / `data_sha256` must match (exit 5). The data sha256 values are placeholders until the owner-approved fetch.
Order of events: Fable review (done, THRESHOLD-LOCKED) -> fetch and prep data (~2.2 GB; no outcome is looked at: the prep manifests contain only row counts, non-null counts and sha256) -> `scripts/e1_build_prereg.py --data-sha off_h0=..,off_a=..,off_b=.. --freeze 'FROZEN <date> ...'` (rebuilds code hashes; also record the sha256 of this document and the TLC manifest) -> freeze commit -> approval file (owner/supervisor) -> run -> score -> adjudication (only matters if a repair on an untouched column occurred) -> report.
**Measured job cost (synthetic, dense columns, real shape: 77k-row bucket, 1 process, 2026-11-18, review):** dcert check 4 s on the 13-column panel and 17-18 s at 33 columns; naive fit 3 s / 15 s; null episode (154k rows, 33 columns, 2 modes + 4 ablations + naive + self-pair) about 4.5 min; so primary job ~7 s, full-width ~35 s, ablation ~18 s. Serial total ~14,000 s (3.9 h); **with 4 shards about 60 min wall**, a 2x margin under the cap. The draft's "1-3 s" came from 2k-row buckets and was wrong by an order of magnitude; with it the draft design (4.2 h serial) would have stopped at exit 6. Real columns are sparser and may be faster or slower: the projection after 30 jobs decides, and exit 6 is an owner decision (raise the cap or drop the ablation phase with `--phases e0,null,inj,full`), logged before the rerun. Per-job runtimes in the report are measured under 4-way parallel load and are labelled as such.

## 10. The drafter's open questions: answers of the review (binding)
1. **Unit.** Column-level stays the unit for coverage and the kills (the plan itself says column-level results are not a batch-level guarantee); strict-ALL false quarantine stays the KILL-3 / PASS-4 measure. Batch-level coverage is mandatory in the report, without a threshold. PASS-1 is not moved to batch level: that would make it depend on the arbitrary panel width.
2. **KILL-6 comparator.** A cross-dataset 1/9 alone is not acceptable as the deciding comparator. The like-for-like clause runs on the E0 feed (same 9 drift types, dcert vs the suites' measured table); the OFF rate against 1/9 is kept as an additional way to fail, with the Q-read denominator.
3. **KILL-1 adjudicator.** No human: the mechanical rule (M) + (D) of section 5, executed by an independent fresh-context agent that adjudicates all 33 columns and never sees dcert's output. "Documented" = a dated public OFF source naming the field, snapshot saved. Default: nothing excused.
4. **Panel width.** 13 columns at 1/64 is acceptable for coverage but favourable for safety (confusable columns may be missing). Added: the full-width arm (33 columns, seed 1, 141 episodes); KILL-1/2/4/6 apply to it. Not all 705 at full width (budget).
5. **Capping rho+.** No cap in E1. A cap would be a new clause added by the reviewer after M1 and would protect the contract from exactly the failure E1 is meant to expose. Coverage lost to a wide envelope is a legitimate result; a wrong repair under a wide envelope is a KILL-2. `target_stats` (m, informative, conflicts, rho+) are recorded per target, results are stratified at rho+ <= 0.05 / > 0.05, and every REPAIR certified at rho+ > 0.05 is listed individually. A cap may be proposed for E2 from this evidence.
6. **Second naive tau.** Yes, tau = 0.01, and not merely as sensitivity: KILL-5 fires if either arm satisfies it. "Identity wins ties" stays (it is the competent choice).
7. **Unpaired-QQ control on E0 only.** Accepted (OFF has no real level shift to confuse with drift). The OFF instrument check is instead that the null pair really contains revisions (control added).
8. **PASS-3.** Keep 30 of 33 at m >= 299 in the seed-1 null episode; do not enlarge the sample. If rare nutrients fail, the label is "underpowered" as the plan says; that is an honest outcome, not a reason to change the rule.

## 11. Reviewer's priors, recorded before any data is downloaded (probability that the event occurs)
| event | prior |
|---|---|
| KILL-1 fires (repair on a real untouched column, unexcused) | 0.07 |
| KILL-2 fires (in-algebra wrong repair) | 0.08 |
| KILL-3 fires (false quarantine > 25%) | 0.20 |
| KILL-4 fires | 0.04 |
| KILL-5 fires (vacuity: a naive arm is as safe and within 5 points) | 0.40 |
| KILL-5 not fired but scope = injected out-of-algebra only | 0.20 |
| KILL-6 fires | 0.08 |
| PASS-1 met (coverage >= 70%, n >= 200) | 0.50 |
| PASS-2 met (E0 60/60) | 0.95 |
| PASS-3 met (>= 30 columns with m >= 299) | 0.55 |
| PASS-4 met (false quarantine <= 10%) | 0.40 |
| controls valid | 0.92 |
| projection over the 7,200 s cap (exit 6) | 0.35 |
| final label STOP / MIXED / PASS / INSTRUMENT-INVALID | 0.52 / 0.30 / 0.10 / 0.08 |
The most likely single outcome is STOP through KILL-5: on in-algebra drifts with a few percent of real revisions a best-fit explainer is expected to repair correctly almost everywhere, while dcert loses coverage to its envelope and coverage clauses. If so, the mechanism claim is dropped as the plan prescribes.
