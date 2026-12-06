# PREREG E2-A (dcert-A kill test on the holdout pair H -> h0) (written 2026-11-19, before any scored run and before H's contents were read)

Status: **the status of record is `prereg_e2a.json` -> `status`** (DRAFT -> THRESHOLD-LOCKED after the Fable review of 2026-11-19 -> FROZEN; the file name keeps
"DRAFT" as E1's did; its sha256 is recorded at the freeze as `doc_sha256`). Review: `reviews/FABLE_E2A_MEASA_REVIEW_2026-11-19.md` (must-fixes F1-F9 applied
in this text and in the code; section 12). No approval file exists. Author: SCHEMA-DRIFT engineering agent (Opus); reviewer: Fable. Machine-readable twin:
`prereg_e2a.json` (params, code and data hashes are rebuilt by `dcert/scripts/a_build_prereg.py e2a`). Plan of record: `PLAN_A_2026-11-19.md`
section 4. Runner: `dcert-e2a` through `dcert/scripts/run_e2a.sh`. Nothing in this file was tuned on H; where a number repeats the plan or E1 it says so.
**Order:** THRESHOLD-LOCK (this text) -> Fable review -> code freeze + selftest -> data sha256 into the JSON -> FROZEN commit -> owner creates
`dcert/results/a/e2a/APPROVED_e2a` -> one scored run.

## 1. Question and product claim under test
Does `dcert-A` (best-fit repair by default, REFUSE only on a closed list of named classes, audit of undeclared changes) repair in-vocabulary
representation drift exactly, never repair wrongly, stay out of the way on untouched real columns, and not lose coverage against the naive best fit?
Claim if it clears A1-A4: "dcert-A is a safe-by-default explainer with named refusals" (a tool claim; novelty low, PLAN_A section 1). No mechanism claim.

## 2. Pairs and roles (the owner's decision of 2026-11-19, with the consequences spelled out)
| role | pair | dates | files (derived Parquet, data/a) |
|---|---|---|---|
| **test pair (holdout)** | H -> h0 | 2026-08-26 -> 2026-09-23 (28 d) | off_8a2ab9ba (H, never opened before the frozen run: only row count 732,399, sha256, schema were read) -> off_3dc10b54 |
| calibration / pool of real revised rows | m2 -> m1 | 2026-06-25 -> 2026-07-26 (31 d) | off_1c2d438c -> off_eac88dec |
| not used by E2-A | h0 -> a, a -> b, b -> c, m1 -> H, H -> any other, c | | (seen: regression only, never a kill input) |

Calibration uses **only pairs that do not involve H or h0**: m2 -> m1 supplies (i) the history file the E1-dcert ablation arm needs (rho+ per column) and
(ii) the pool of real revised rows for the frontier's extra revisions. m1 -> H is excluded because it involves H; h0 -> a is excluded because it involves h0,
the new side of the test pair. dcert-A itself has no calibrated parameter: tau, margins and minima are constants fixed in text (section 6, `Params`).

### 2.1 The reversed-time-order issue (declared)
The holdout is the revision ~4 weeks **before** h0. Every design decision of dcert-A and every post-mortem fact about OFF concerns h0, a, b (and c's metadata),
i.e. revisions **later** than H. Therefore H -> h0 is *retrospective*, not prospective: anything that changed in OFF's processing after H and was visible in
h0 -> a / a -> b (the undeclared reprocessing of post-mortem 1.3, precision changes, recounts, back-fills) may or may not exist in H -> h0. This cuts both
ways: it can make H -> h0 quieter (the audit finds fewer cells: A6 may be VOID) or contain other, unseen upstream changes. In addition **h0, the new
delivery of the test pair, is not unseen**: it was the old side of the E1 calibration pair h0 -> a (its identity conflicts, 10-column table of post-mortem 1.3,
etc.). What is unseen is H, and the pairing H -> h0. The holdout is a holdout of the *old* side and of the pair, not of every value of h0. Nothing here is
prospective; a prospective test needs a revision after c.

## 3. Everything learned from E1 raw data and since (binding post-hoc disclosure; forking paths)
The decision rule of dcert-A was designed **after** seeing all of the following; the 13 families, the injector, the panel and Q are E1's unchanged.
1. E1 verdict STOP: KILL-3 false quarantine 0.95; the naive tau 0.05 arm repaired 325/325 in-algebra targets with 0 wrong repairs (post-mortem section 0).
2. Post-mortem K1-K7: revision rate a -> b about 2x h0 -> a; 40-77% of a -> b conflicts on rows with unchanged `last_modified_t`; the mixed-regime date check false-fires on
   `created_date`; the true hypothesis had <= 1.7% conflicts and rivals near 100%; only `nutriscore_grade`, `nova_group`, `trans_fat_100g` passed the envelope; all ten prepared
   buckets of a -> b were used; the 6-column table of undeclared changes (`energy_kcal` 423 -> 423.0769, `ingredients_n` 12 -> 9, `monounsaturated_fat` NULL -> value, ...);
   `scans_n` / `unique_scans_n` 11.6% of witnesses changed on a -> b (a real counter refresh).
3. The two half-repaired swap episodes of dcert E1 (`energy_kcal+energy_kj`, seeds 2, 3) and six naive tau 0.01 calcium/iron half-swaps. Regression fixtures of scorer v2
   (`dcert/crates/dc-cli/tests/fixtures/e1_half_swaps.json`, 8 episodes: all must score wrong).
4. PLAN_A section 0 (post-hoc, seen pair a -> b): non-zero shares (`vitamin_d` 0.020, `trans_fat` 0.081, `alcohol` 0.118, `vitamin_a` 0.207), most-similar column pairs
   (`trans_fat/vitamin_d` 0.931, `alcohol/vitamin_d` 0.896, ...). They chose the frontier's two ambiguity probes (scale on `vitamin_d`, `trans_fat`; swap on `trans_fat/vitamin_d`,
   `alcohol/vitamin_d`). c's size and date; the existence of `rev`, `last_updated_t`, `last_modified_by`.
5. **The one-day hunt (hunt/HUNT_RESULTS.md), finished before this draft**: one CONFIRMED real wrong repair by the naive arm (ROR v1.45.1 -> v1.45.2, `types <- ror_display_lang`, a recode onto a
   99.88%-constant column; identity conflict 15.5% > tau). **dcert-A therefore has a named class `NEAR_CONSTANT_TARGET` that was added because of the hunt, before the freeze** (share >= 0.95,
   recodes only). The same refusal would also have been reached by `AMBIGUOUS_RECODE` (non-injective map); the explicit class exists for clarity. Unit test + a 400-row real extract of the
   ROR pair as a regression fixture (public data, not OFF, not H). **No hunt data is E2-A test data.** The hunt also found that the naive arm crashed with INT64 overflow on full WEO / OWID
   tables (micro-units); fixed before the freeze by widening witness values to i128 (`dc-io`, `fit.rs`) with a unit test; behaviour on values within the old range is unchanged (all E1 tests green).
6. Engineering facts that follow from the design and are predictions, not results: `scans_n` and `unique_scans_n` are expected to be refused `HEAVY_REVISION` on null episodes whenever their
   revision rate exceeds tau (A2 counts that as action: 2 of 33 columns = 6.1% on its own, against the 10% line); dcert-A has no mixed-regime check for categorical columns; the audit does not
   compute the effect of undeclared changes on registered queries (PLAN_A section 1 lists it; not implemented in this version).
6b. **Seen by the reviewer (2026-11-19, manifests and synthetic timing only; no data file was opened):** the tracked manifests of the six non-holdout files give non-NULL counts per column;
   `scans_n` has 242,989 (m2), 242,843 (m1), 242,397 (h0), 243,205 (a), 283,049 (b), 265,738 (c) non-NULL values, i.e. the scan-counter refresh of post-mortem 1.2 sits between a and b. H's
   manifest carries no counts. The reviewer therefore expects NO counter refresh inside H -> h0 (a guess from neighbours, not a look at H). Synthetic job timings (750,000 synthetic rows,
   `dcert-e2a selftest`) were used to size the budget (section 9). Nothing else.
7. Frozen-code note: E1's frozen files `fit.rs`, `dc-io/lib.rs`, `transform.rs`, `lib.rs`, `Cargo.toml` changed (i128, new modules, new binaries) so E1's own code hash no longer matches; E1 stays
   reproducible from the commit of its freeze. `naive.rs`, `pipeline.rs` are untouched; the naive arms of E2-A are the E1 naive arms.

## 4. Data preparation and gates
Prep: `dcert/scripts/a_prep_off.py` (v2: E1 columns + `rev`, `last_updated_t`, `last_modified_by`), already run (data_plan_A.md). The 33 E1 columns and hash buckets 0..9 of 64 are used as in E1.
sha256 of the four files go into `prereg_e2a.json` -> `data_sha256` (H: `94a75a93...2506fb` from its manifest; the others from theirs). The runner verifies them before anything is opened. The footer of H was
read for the schema only; no statistic of H was computed, no query run.

## 5. Episodes (all on H -> h0 with E1's buckets: null episodes use 2 buckets per seed, injections 1)
| set | jobs | content | arms |
|---|---|---|---|
| `null` | 5 | real pair, nothing injected, all 33 columns, strict ALL mode | dcert-A, naive 0.05, naive 0.01, naive+guards; E1-dcert on seed 1 |
| `inj` (primary) | 564 = 141 specs x **4 seeds** (seeds 1-4: buckets 0, 2, 4, 6; scale exponents 2, 3, -2, 3) | E1's 13 families (D1-D9, O1-O4) on the 9 Q-read + target + 5 context columns | dcert-A, naive 0.05, naive 0.01, naive+guards |
| `full` | **48** = the first 4 specs of every family in seed 1's ordered list (all when a family has fewer; listed in `params.budget.full_specs`) | all 33 columns | same four |
| `abl` | **48** (the same list) | seed 1 | **E1-dcert** (envelope from m2 -> m1, registered Q) and dcert-A |
| `frontier` | 1,125 = 5 seeds x 15 specs x 5 m x 3 amp | witness subsample m in {20, 50, 100, 300, 1000} x extra real revisions 0 / 5 / 20% of witness rows (replaced by a real revised row of m2 -> m1, i.e. arbitrary revisions) on D1, D2 x4, D3, D4 x2, D5 x2, D6 x4, D8; probes: D2 on `vitamin_d`, `trans_fat`; D6 on `trans_fat/vitamin_d`, `alcohol/vitamin_d` | same four |
| `audit` | 1 | `audit(H, h0)`, full files, edit clock `last_modified_t`; writes a blind sample of <= 50 cells per kind | detector |
Injections, scale exponents per seed, no-op handling, the D3 leap-day filter and the Q (3 group-by queries) are E1's, unchanged.
**Trim (review F1, budget):** the draft had 705 primary, 141 full-width and 141 ablation jobs. Measured on synthetic data of the real size a full-width job costs 42 s and a primary job 9 s;
the draft's chain was 4.1 CPU-hours at those rates (2.7 at E1's real-data rates), above the owner's 3-hour rule. Cut, before any data: primary seed 5 (in-algebra n stays 260 >= E1's 200
minimum), full-width and ablation to 48 specs that keep every family and the Q-read D9 / O4 targets A4 needs. Null episodes (A2) and the frontier (A1, A5) are untouched. Not cut on any result.
**Frontier amplification (answer to question 2, declared limit):** a replaced row is the m1 row of ANOTHER product that was edited between m2 and m1. This is an unstructured, non-adversarial
revision (the new value is unrelated to the old one), the model of the worst-case argument of claim (b) only in the sense "arbitrary", never "adversarial". It is not a simulation of real revisions
(same product, correlated values, precision changes, recounts) and it mostly pushes every arm above tau. Cells with amplification > 0 therefore count for A1 (a wrong repair is wrong whatever the
noise) but support NO statement about robustness to real or structured revisions; the report must say "random cross-product row replacement".

## 6. Arms
- **dcert-A**: `dc-engine/src/dcert_a.rs`. REPAIR(h) iff h is in the vocabulary, conflict rate <= tau = 0.05 on all witnesses and every rival that is not repair-equivalent on the whole new batch
  has |D| >= 30 distinguishing rows with >= 0.80 agreeing with h and <= 0.20 agreeing with the rival. Refusal classes (closed list, each an explicit tested detector):
  `HEAVY_REVISION` (best hypothesis above tau), `NON_VOCABULARY_FIT` (affine fit), `NEAR_CONSTANT_TARGET` (recode onto a column with >= 0.95 one value), `AMBIGUOUS_RECODE` (non-injective map, < 10 witnesses per
  old code, unseen new codes, or recode rival not separated), `FEW_WITNESSES` (< 30 informative witnesses for a non-identity repair), `AMBIGUOUS_SCALE`, `AMBIGUOUS_SWAP`, `MIXED_REGIME`
  (numeric, non-monotone columns: |log10(median fresh / median re-delivered)| > 0.5 on the repaired values, >= 100 rows each), `PARTIAL_UNIT` (a swap / rename group is repaired as a whole or not at all).
  Constants: `Params::default()` (hashed through `params`). None was tuned on data; 0.95, 10, 0.5, 100 are new.
  **PASS is stricter than PLAN_A's table (review F6, declared):** the code applies the same rival test to the identity. An untouched column whose identity is below tau but cannot be separated
  from a rival that would repair differently (|D| < 30 or the margin fails) is REFUSED (`AMBIGUOUS_*`), not passed; a column with no informative witness is REFUSED (`FEW_WITNESSES`). Both count as
  action in A2. This protects against a silent pass under ambiguity and costs A2; it is kept as built and not tuned.
  **Non-goals of this version (answer to questions 4-5; not tested, so not claimed):** a mixed-regime check for categorical and date columns (E1's O4 family injects numeric columns only, so E2-A
  cannot see this gap; the product text must say "numeric columns only"); the effect of audit findings on registered queries (the audit lists cells and kinds; the report must not claim a query effect).
- **naive tau 0.05 / naive tau 0.01**: E1's arms, `naive_check_multi`, unchanged.
- **naive + guards**: tau 0.05, >= 30 informative witnesses for non-identity, vocabulary only, no margin test, no mixed-regime check, no unit rule.
- **E1-dcert** (ablation, seed 1 only): the E1 certification pipeline with calibration from m2 -> m1; there is no claim attached to its result.

## 7. Scorer v2 (fixes the KILL-2 mismatch)
An arm's episode is **wrong** iff (a) ANY column with decision REPAIR differs from the truth column on the whole new batch (exact DECIMAL(24,6) for numerics, a view that does not evaluate = all rows differ),
OR (b) at least one column is REPAIR and a registered query differs from the truth, OR (c) a multi-column unit (swap) has some but not all of its columns REPAIR.
**covered** (exact repair of an in-algebra injection) = all injected columns REPAIR and not wrong and Q equal and the whole table equal. The E1 wording ("target == REPAIR") is gone; `arms.rs::wrong_v2` is
the single implementation and the 8 E1 half-swap fixtures must score wrong (test `scorer_v2_fixture_e1_half_swaps_are_wrong`). The reviewer is asked to compare this paragraph with the code line by line.
Silent pass (A4): decision PASS on the injected column, Q reads it, the unrepaired delivery runs and is wrong by > 1% (E1's `SILENT_REL`).

## 8. Kill lines (any one of A1-A4 = STOP-A: ship report-only, no auto-repair) and claim lines
- **A1** any wrong repair by dcert-A (scorer v2), on primary, full-width, frontier or null episodes. (Strict: one is enough; the one-sided 95% upper bound is reported.)
- **A2** action (REPAIR or any REFUSE) on real untouched columns of H -> h0 in strict ALL mode > **10%** of cells (point estimate over null episodes: 5 seeds x 33 non-key columns; CI and column-clustered rate reported).
  **`HEAVY_REVISION` counts (answer to question 1, locked).** The product promises "revisions never gate" and "stays out of the way on untouched columns"; a REFUSE of any class sets exit code 20 and
  withholds the column, which is a gate from the user's side. A counter that really moved is a true observation and a false alarm at once; A2 measures the false alarm. The split by class is reported, never used.
- **A3** coverage of in-algebra injections (primary, non-no-op) by dcert-A < coverage of naive tau 0.05 minus **5 points** (one-sided: a higher dcert-A coverage never fires).
- **A4** any D9 (gross -> net, x0.93) target repaired by dcert-A (primary + full-width), or any O4 (mixed regime) episode on a Q-read column passed silently by dcert-A.
- **A5 (claim line; removes the margin-rule claim and the empirical half of (b); does not stop the product)** fires if on the in-algebra frontier naive+guards has **fewer than 5** wrong repairs (draft: 0;
  one or two episodes of 1,125 are an anecdote, not a premise), or dcert-A abstains in < 0.80 of the cells where some baseline arm (naive 0.05, naive 0.01, naive+guards) is wrong, or dcert-A is wrong in one
  of them, **or dcert-A covers < 0.80 of the cells that naive+guards repairs exactly and where no baseline arm is wrong** (answer to question 3: without this a rule that refuses the whole frontier
  "coincides" perfectly, which is E1's failure again; 0.80 mirrors the abstention line and is a convention, not derived). Then the rule ships as plain guards.
- **A6 (claim line, audit on H -> h0)**: usage-statistics fields (`scans_n`, `unique_scans_n`) are reported per field but excluded from every count below (review F4: a counter refresh is not
  reprocessing of the data and would fill both thresholds alone). With >= 200 changed cells on unedited records the named patterns must cover >= 70% of them and the adjudicated kind-agreement of the blind sample must be >= 0.80, else the audit claim
  is dropped. **Fewer than 200 cells = VOID, not a pass.** The adjudication is an independent agent of another model family labelling `blind_audit_sample.json` (no detector label, no pair, no clock; taxonomy given), written to
  `results/a/e2a/adjudication_e2a.json` as `{"labels": {"cNNNN": "<kind>"}}`; agreement = exact kind match against `audit_sample_key.json`; missing labels = INCOMPLETE. Registered measurement (no threshold): share of U1 records
  with `last_updated_t` moved, next to the base rate (share of ALL unedited records with `last_updated_t` / `rev` moved). The blind sample is written by the audit job itself, inside the frozen run, before any adjudication can exist.
  The adjudicator's written rule is the taxonomy and its order of application shipped inside the blind file (`dc-engine/src/audit.rs::TAXONOMY`, integer categories shown as type `IntCategory`); the adjudicator is not Claude
  (Gemini through `agy`, or an OpenCode model), receives that file only and is never shown the key. What this agreement means: the detector implements the stated rule on real cells. It does not show why a value changed.
- **Instrument check (review F5).** A PASS needs: at least one non-no-op D9 episode and one non-no-op Q-read O4 episode (A4 has something to test), and in every null episode >= 0.5% of the witnesses with a moved
  `last_modified_t` (E1's `MIN_TOUCHED_SHARE`: without real revisions A2 is empty). Otherwise the label is INSTRUMENT-INVALID (exit 7), never PASS-A. A kill line that fired stands regardless.
- **Label** = PASS-A (complete, A1-A4 clear, instrument valid) / STOP-A / INSTRUMENT-INVALID / INCOMPLETE. CIs: Clopper-Pearson two-sided 95%; rates reported with k/n.
- **What a PASS-A may and may not be called.** "On one retrospective OFF pair, with injected drifts, dcert-A made no wrong repair in N episodes (one-sided 95% upper bound stated), acted on x% of untouched columns and
  kept naive coverage within 5 points." Not: safe on real drift (no real drift is in the test), not prospective, not beyond OFF.

## 9. Budget, order, resumability, exit codes (rewritten by the review, F1)
**Hard limit: the owner's rule "a job above 3 hours needs asking".** Read strictly as CPU-hours of job time summed over all shards. Cap **3,000 s cumulative per shard** (DEVIATION E2A-D1, 2026-11-19: raised from 2,550 s by the owner after the 30-job projection exited 6 at 2,730 s; design, plan, weights and thresholds unchanged), 4 shards = 12,000 s = 3.33 CPU-hours
(owner-approved above the 3 h rule; the cap is checked before each job; the remainder covers the last job of each shard, the incremental build and the scorer); wall clock <= 50 min + build.
(Original text: cap 2,550 s per shard, 10,200 s = 2.83 CPU-h, <= 43 min.) One `flock` holder
(`/home/user/flyproj/.orchestra/cpucompute.lock`), `nice -n 15`, cargo `-j 2`, DuckDB 2 threads; never `gpu.lock` / `cpu.lock`.
Estimate (jobs: 1 audit, 5 null, 564 primary, 48 full-width, 48 ablation, 1,125 frontier):
| rate | primary | full | abl | frontier | null | sum |
|---|---|---|---|---|---|---|
| synthetic, 750,000 rows, measured by the reviewer (pessimistic: denser than OFF) | 9.0 s | 42 s | 6.8 s | 0.85 s | 115 s | **8,980 s = 2.5 CPU-h**, 37 min wall |
| E1 real-data rates scaled (E1 measured 5.3 s primary) | 5.5 s | 26 s | 4.2 s | 0.8 s | 150 s | **6,300 s = 1.75 CPU-h**, 26 min wall |
Projection: after its 40th primary job each shard projects its chain from the measured mean with weights full 5, abl 1, frontier 0.2, null 30 (units of a primary job) and exits 6 if over its cap.
Reaching the cap = exit 42; raising it or cutting jobs after a partial run is an owner decision and a logged deviation. Records: `episodes.s<k>of4.jsonl` (append-only, job id = resume key; a rerun skips finished ids);
verdict `verdict_e2a.json` is a pure function of them plus the optional adjudication. Exit: 0 done, 2 usage, 3 partial, 4 no approval, 5 not frozen / params / code / data mismatch, 6 over budget, 7 instrument invalid,
42 cap or a kill line fired.

## 10. Honest predictions (drafter's, not the reviewer's priors; recorded before any run)
A1 clears 0.70 (the main risk is a probe or amplification cell where a wrong member fits inside the margin); A2 clears 0.70 (`scans_n`, `unique_scans_n` and any column with a revision rate above 5% are refused; 2/33 = 6.1% before anything else);
A3 clears 0.85; A4 clears 0.85; all four 0.40. A5 fires 0.55 (naive+guards is wrong only in the probes at small m). A6 VOID 0.45. These numbers are above the plan's 0.60 for A1-A4 only if the plan's priors were pessimistic; the reviewer should overrule.

## 11. The drafter's questions, answered by the review (binding)
1. `HEAVY_REVISION` on counters counts as action in A2. Kept strict (section 8, A2).
2. Cross-product row replacement is acceptable as a noise stress with the limit stated in section 5; it supports no claim about real or structured revisions.
3. Yes: A5 now also needs retained coverage >= 0.80 outside the unsafe cells and >= 5 wrong repairs by naive+guards.
4. E1-dcert on seed 1 is enough; it carries no claim and was cut to 48 specs.
5. Neither the categorical mixed-regime check nor the query-effect audit has to exist before the freeze: no kill line or claim line of E2-A reads them. Both are declared non-goals (section 6) and may not
   appear in any claim that cites E2-A.

## 12. Review record (Fable, 2026-11-19) and reviewer priors (recorded before any run; `prereg_e2a.json` -> `reviewer_priors_2026-11-19`)
Must-fixes applied: F1 budget (cap 4 x 2,550 s, plan trimmed, weights from measured synthetic timing); F2 A5 thin-premise and refuse-everything loopholes; F3 A6 / audit: blind sample names integer
categories, the written rule ships in the sample; F4 usage-statistics fields out of every audit total; F5 instrument check and label INSTRUMENT-INVALID; F6 PASS-with-rival-test declared; F7 non-goals;
F8 PASS-A wording limits; F9 prereg builder hashes every compiled source and records `doc_sha256`.
Priors: A1 clear 0.80; A2 clear 0.75 (risks: `MIXED_REGIME` false fires on sparse or counter columns, F6 refusals; a scan-counter refresh is NOT expected in this pair); A3 clear 0.70 (one injected
numeric column refused in every seed costs about 7 points); A4 clear 0.85; all four 0.40; PASS-A 0.37, STOP-A 0.52, INSTRUMENT-INVALID 0.03, INCOMPLETE / over budget 0.08. A5 fires 0.75.
A6: VOID 0.40, SUPPORTED 0.25, DROPPED or INCOMPLETE 0.35.

---
**DEVIATION E2A-D2 (2026-11-19).** The first launch stopped with a SQL Conversion Error in frontier jobs (dcert-A rival/candidate SQL used CAST across columns of different types, e.g. a string barcode column vs an integer column, or the 'unknown' sentinel in a grade column). Fix: `dcert_a::inverse_expr_try` (TRY_CAST copy of `Transform::inverse_expr`, used by the rival test and the repair-magnitude statistic) so non-convertible values count as mismatches instead of aborting the job. Design, plan, thresholds, injections, baselines and scoring are unchanged. Jobs completed before the crash used only convertible values, where TRY_CAST equals CAST, so their records are unaffected. See dcert/DECISIONS.md D-12.
