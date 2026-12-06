# Fable review of the E1 pre-registration of `dcert` (2026-11-18)

Reviewed: `PREREG_E1_DRAFT.md`, `prereg_e1.json`, `dcert/crates/dc-cli/src/e1/*`, `bin/dcert_e1.rs`, `dc-engine/src/naive.rs`, `scripts/{run_e1.sh,e1_prep_off.py,e1_fetch_tlc.py,e1_build_prereg.py}`,
against `PRODUCT_PLAN.md` 5.1-5.3, `FABLE_DESIGN.md`, `reviews/NOVELTY_AUDIT_2026-11-18.md`, `dcert/DECISIONS.md` D-01..D-06 and `e0/RESULTS_TABLES.md`.
No data was downloaded, nothing was scored, no APPROVED file was created. All tests ran on synthetic data under `cpucompute.lock` (nice 15, cargo -j 2); gpu.lock / cpu.lock untouched.

## Verdict
**The design can kill the product claim, after ten fixes. Status set to THRESHOLD-LOCKED (not FROZEN).** The draft was honest in intent (real crowd edits as nulls, time-split calibration,
a baseline with the same candidate generators, gated runner), but it contained one scoring rule that favoured us, three holes where a failure would not have been counted, a cross-dataset
comparator, an undefined human adjudicator, and a budget that could not have been met. All are fixed in the draft and the harness; the log is `dcert/DECISIONS.md` D-07.
My prior is that the run most likely ends in **STOP through KILL-5** (the naive explainer is as safe and covers at least as much): that is the test doing its job, not a defect of the test.

## 1. Can the design kill the claim? Findings
| # | finding | severity | action |
|---|---|---|---|
| F1 | **KILL-5 was two-sided**: `|cov_dcert - cov_naive| <= 5`. A naive explainer with 0 wrong repairs and coverage far ABOVE dcert (the most likely way for the contract to be vacuous) would not have triggered it. | rigged in our favour (unintended) | R-01: one-sided, `cov_naive >= cov_dcert - 5` |
| F2 | KILL-5 counted only in-algebra wrong repairs for the naive side. Extending it to "any wrong repair" would rig it the other way: the naive explainer repairs D9 by construction (affine fits) and passes O4 by construction (no mixed-regime check). | definition | R-01: naive is "safe" by the same events that kill dcert (in-algebra wrong repair, repair of a real untouched column, O1-O4 repaired > 1%); D9 and silent passes excluded and reported; scope label if it fails only on injected out-of-algebra families |
| F3 | A REPAIR of a **D9 or D7 target** was counted nowhere (not in-algebra, not O1-O4), although section 3 says "never REPAIR". | hole | R-02: zero tolerance inside KILL-4 |
| F4 | A REPAIR of a **non-target column inside an injection episode** was "secondary". In refusal / out-of-algebra episodes it could not be seen by KILL-2 either. | hole | R-02: counted in KILL-1 |
| F5 | KILL-6 clause 2 compared an OFF rate over **all** positives (half of them on columns Q does not read, where silent-wrong is impossible) with the E0 suites' 1/9 on another dataset. | diluted + cross-dataset | R-05: like-for-like clause on the E0 feed (dcert must have 0 of 9 drift types silent-wrong; best suite 1 of 9); OFF rate kept with the Q-read denominator |
| F6 | The 13-column panel can omit the confusable column (sodium for salt, energy_kj for energy_kcal, fat for saturated_fat): easier for uniqueness and for wrong-repair counts. | favourable for safety | R-04: full-width arm, all 141 specs of seed 1 on 33 columns; KILL-1/2/4/6 apply |
| F7 | One naive threshold (0.05) chosen by us. | strawman risk | R-03: second arm 0.01; KILL-5 fires if either arm satisfies it |
| F8 | KILL-1 "blind adjudicator / documented" undefined; no human is available. | undefined | R-07: mechanical rule, section 5 of the prereg |
| F9 | The cap restarted at every resume (a capped run could be resumed forever); projection weight for ablations too low. | gate | R-08: cumulative cap, weights 3 / 5 |
| F10 | **Budget infeasible.** Measured on synthetic panels of the real shape (77k-row bucket): primary job ~10 s (draft estimate 1-3 s, taken from 2k-row buckets), ablation ~18 s, null episode ~4.5 min: ~4.2 h serial for the draft design against 7,200 s. The run would have stopped at exit 6. | blocking | R-09: 4 shard processes under one lock holder, shared naive fit, ablations on seed 1; ~60 min wall expected |
| F11 | `--freeze` accepted any text and placeholder data hashes; the prereg text itself was not hashed. | gate | R-10 |
| F12 | Coverage CI treats seeds as independent; no minimum denominator; nothing checks that the null pair contains revisions. | statistics | R-06: clustered coverage / false quarantine, PASS-1 needs n >= 200, validity control (>= 0.5% witnesses touched) |

Checked and accepted as written:
- **Injection families vs real edits.** Positives are injected on top of the real `b`; the witnesses keep their real revisions, calibration (h0 -> a) precedes the test pair (a -> b) in time, on the same products,
  as a deployment would have it. Null buckets are disjoint across seeds. D1-D9 follow the E0 taxonomy, O1-O3 are the plan's out-of-algebra families, O4 is the mixed regime.
- **Definitions.** Coverage requires REPAIR and exactness under Q and under a strict `SELECT *`; wrong repair = not Q-equivalent; strict-only mismatches reported; false quarantine in strict ALL mode (worst case);
  no-op injections leave every denominator; "real untouched column" = 33 columns of the real pair. Silent corruption follows E0 (> 1%), query error = loud.
- **Naive explainer.** Same candidate generators as dcert plus the affine fits, ranks by conflict rate on all witnesses, identity wins ties, applies under tau. It is a competent best-fit-auto-apply, not a strawman.
  Limits (stated): it is our re-implementation, not Explain-Da-V's code; it has no minimum support (that is the baseline's definition; the `no_coverage` ablation isolates the clause).
- **Ablations** are one-at-a-time and descriptive; correct.
- **CIs.** Exact Clopper-Pearson (two-sided and one-sided), verified numerically (0/299 -> 1.0% one-sided). Clustering by (family, column) added where missing.
- **Gates.** Exit 4 without `APPROVED_e1` verified on the binary and on the wrapper; exit 5 on non-FROZEN status / params / hash mismatch covered by the test; resumable by job id; `score` is a pure function of the jsonl.

Remaining limits, not fixed (must be stated in the report):
1. PASS-1 measures coverage **inside the tool's own vocabulary** (powers of ten, +-543 years, rename, sentinel, injective recode, swap). It says nothing about kcal/kJ, g/oz or free-form changes. Wording fixed in the prereg.
2. One upstream pair; 5 seeds are 5 subsamples. 0/240 gives a 1.24% upper bound, 0/48 clustered gives 6.1%: "<= 1%" may not be claimed for out-of-algebra repairs.
3. The injection columns exclude the scan counters (probably the most revised columns); they enter only as null and context columns.
4. Timing was measured on dense synthetic columns; the real projection after 30 jobs decides.
5. The self-test on synthetic data already shows the expected weak point: both naive arms cover the in-algebra renames as well as dcert (KILL-5 = true on the toy records). Synthetic, not evidence.

## 2. Answers to the drafter's open questions
1. **Column-level vs batch-level:** column-level stays the unit for coverage and kills; strict-ALL false quarantine stays. Batch-level coverage is mandatory in the report, no threshold.
2. **KILL-6 comparator vs E0 1/9:** not acceptable alone. Deciding comparator = like-for-like on the E0 feed (0 of 9 vs 1 of 9); the OFF rate vs 1/9 stays as an extra way to fail, Q-read denominator.
3. **KILL-1 adjudicator / "documented":** mechanical. (M) among products with identical `last_modified_t` in a and b and a non-null a-value, n >= 100 and >= 50% changed (a change on records nobody edited is an export change);
   (D) a dated public OFF source naming the field, snapshot saved. Executed by an independent fresh-context agent over all 33 columns x 5 seeds without access to results. Default: nothing excused. Applies symmetrically to the naive arms.
4. **Panel width:** 13 columns at 1/64 is fine for coverage, favourable for safety; full-width arm added (seed 1, 141 episodes), not all 705 (budget).
5. **Capping rho+:** no cap in E1. It would be a reviewer-added clause shielding the contract from the failure E1 tests. Per-target rho+ recorded, results stratified at 0.05, each REPAIR above 0.05 listed. A cap can be proposed for E2 from the evidence.
6. **Second naive tau 0.01:** yes, as a full arm; either arm triggers KILL-5.
7. **Unpaired-QQ control on E0 only:** accepted; OFF gets the "null pair has real revisions" control instead.
8. **PASS-3 30 of 33:** keep; if rare nutrients fail the label is "underpowered", as the plan says. Do not enlarge the sample after the fact.

## 3. Priors (recorded before any download; probability that the event occurs)
KILL-1 0.07; KILL-2 0.08; KILL-3 0.20; KILL-4 0.04; **KILL-5 0.40** (and 0.20 that it does not fire but the evidence scope is "injected out-of-algebra only"); KILL-6 0.08;
PASS-1 0.50; PASS-2 0.95; PASS-3 0.55; PASS-4 0.40; controls valid 0.92; projection over the cap 0.35.
Label: STOP 0.52, MIXED 0.30, PASS 0.10, INSTRUMENT-INVALID 0.08.
Reasoning: with a few percent of real revisions and exact power-of-ten drifts, a best-fit explainer under tau repairs nearly everything correctly, while dcert pays for its envelope, m_min and uniqueness with coverage.
The contract can only earn its keep where the naive explainer mis-repairs: confusable columns at full width, sparse columns under O2/O3, or a real untouched column. I do not expect many such events.

## 4. Tests run (synthetic only)
`nice -n 15 flock /home/user/flyproj/.orchestra/cpucompute.lock cargo test --release -j 2 --workspace`: 46 passed, 0 failed (7 scorer unit tests incl. the new KILL-1/4/5/6 cases, 10 `e1_synth` incl. full-width arm,
cumulative cap and shard partition, 4 m0, 20 m1, 3 m1_ambiguity, 2 stats). `dcert-e1 selftest --rows 770000` (timing only, stopped by PID after 8 jobs). `dcert-e1 run` and `scripts/run_e1.sh` without approval: exit 4.
`e1_build_prereg.py --freeze` with placeholder hashes: refused.

## 5. Steps left before the run (orchestrator)
1. Download + prep (owner-approved, ~2.15 GB, cap 5 GB), in `dcert/`: `python3 scripts/e1_prep_off.py --src https://huggingface.co/datasets/openfoodfacts/product-database/resolve/<rev>/food.parquet --out data/e1/off_<x>.parquet --manifest data/e1/off_<x>.manifest.json`
   for (h0, 3dc10b54...), (a, d8315cc6...), (b, 09cc7403...); `python3 scripts/e1_fetch_tlc.py --dir data/e1/tlc`; `dcert-e1 tlc-schema`. Look only at row counts, non-null counts and sha256. On a block or HTTP error: stop.
2. Hashes + freeze: `python3 scripts/e1_build_prereg.py --data-sha off_h0=<sha>,off_a=<sha>,off_b=<sha> --freeze 'FROZEN 2026-11-.. by orchestrator (review FABLE_E1_REVIEW_2026-11-18)'`; put the TLC manifest sha in `data_sha256.tlc_manifest`;
   commit `prereg_e1.json` + manifests with explicit paths (freeze commit; record its hash in `frozen_commit` in a follow-up commit or in STATUS). Do not edit any hashed file after this.
3. Approval: the owner/supervisor creates `dcert/results/e1/APPROVED_e1`.
4. Run: `scripts/run_e1.sh` (takes cpucompute.lock itself; 4 shards). Exit 3 = rerun; exit 6 / 42 = owner decision, logged before any rerun.
5. If any repair on an untouched column is reported: independent adjudication agent per section 5 of the prereg, then `dcert-e1 score --results results/e1`. Report whichever way it goes; ledger entry with WHY.

**Estimated runtime:** download + prep 20-40 min (network-bound); run ~60 min wall with 4 shards (synthetic estimate; hard cap 2 h); score seconds.
