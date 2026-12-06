# Fable review: PREREG E2-A and PREREG MEAS-A (2026-11-19)

Reviewed: `PREREG_E2A_DRAFT.md` + `prereg_e2a.json`, `PREREG_MEAS_A_DRAFT.md` + `prereg_meas_a.json`, code of commit `6f7bd6c`
(`dc-engine/src/{dcert_a,audit,report}.rs`, `dc-cli/src/e2a/*`, `dc-cli/src/meas/mod.rs`, both binaries, both wrappers, tests), against `AGENTS.md`,
`APPROACH_2026-11-19.md`, `PLAN_A_2026-11-19.md`, `reviews/E1_POSTMORTEM_2026-11-19.md`, `hunt/HUNT_RESULTS.md`.
What I read of the data: the seven tracked manifests (row counts, non-NULL counts of the six non-holdout files, column lists, sha256). **No Parquet file was
opened; H was not touched** (its manifest has no counts). What I ran: `cargo test --release --workspace` (synthetic) and one `dcert-e2a selftest` on
750,000 synthetic rows for timing, all under `cpucompute.lock`, nice 15. Nothing was scored. No approval file was created.

## Verdicts
- **E2-A: FREEZE-AFTER-FIXES.** Fixes F1-F9 applied; frozen.
- **MEAS-A: FREEZE-AFTER-FIXES.** Fixes G1-G8 applied; frozen. It needed no data inspection beyond manifests: every pair file is hashed in a manifest,
  the presence of `rev` / `last_updated_t` is in the manifests, and no threshold depends on a value of the data.

## E2-A: findings and fixes
| id | finding | fix |
|---|---|---|
| F1 | **Budget above the owner's 3-hour rule.** Measured on synthetic data of real size: primary 9.0 s, full-width 42 s, ablation 6.8 s, frontier 0.85 s, null 115 s. The draft's chain = 14,800 s (4.1 CPU-h) at these rates, about 9,900 s (2.7 CPU-h) at E1's real rates; its cap was 4 x 7,200 s = 8 CPU-h. The draft's weights (full 4, abl 3, frontier 0.3) were guesses. | Cap 2,550 s per shard (4 shards = 2.83 CPU-h, wall <= 43 min). Plan trimmed before any data: primary 4 seeds (564 jobs), full-width and ablation 48 specs (first 4 per family, all 13 families, Q-read D9 / O4 kept). Null (A2) and frontier (A1, A5) untouched. Estimate 2.5 CPU-h pessimistic, 1.75 expected. Weights 5 / 1 / 0.2 / 30. |
| F2 | **A5 could be passed by refusing everything** (only abstention inside unsafe cells was tested) **and by one single wrong baseline episode.** | A5 also fires when naive+guards has < 5 wrong repairs, or when dcert-A keeps < 0.80 of the exact repairs of naive+guards in cells where no baseline is wrong. Tested. |
| F3 | Blind audit sample: `nova_group` was shown as type `Int`, so an adjudicator following the taxonomy would label 3 -> 4 `recount` while the detector says `recode`: a built-in disagreement. The taxonomy text did not say in which order the kinds apply. | Integer categories shown as `IntCategory`; one taxonomy with its order of application (`audit.rs::TAXONOMY`, `TAXONOMY_ORDER`) is shipped in the blind file of both experiments. |
| F4 | **A6 would be filled by scan counters.** `scans_n` / `unique_scans_n` are usage statistics; a refresh alone would give >= 200 cells and 100% "recount" coverage. | Statistics fields are reported per field and excluded from every total and from the sample. |
| F5 | A4 could report "not triggered" with zero testable episodes; A2 could be clear on a pair without real revisions. | Instrument check; label INSTRUMENT-INVALID (exit 7). A fired kill still stands. |
| F6 | Code is stricter than PLAN_A's PASS row: the identity must also beat every rival by the margin, and a column without informative witnesses is refused. Not in the draft text. | Declared in section 6; kept as built (it costs A2, it is not a favour). |
| F7 | No categorical mixed-regime check, no query-effect audit. | Declared non-goals; no line reads them (O4 injects numeric columns only). Not required before the freeze. |
| F8 | Nothing limited what a PASS-A may be called. | Wording limit in section 8. |
| F9 | The prereg builder did not hash `check_a.rs`, `e1/runner.rs`, the test helper, and for MEAS-A the E1 modules compiled into the same library; no `doc_sha256`. | Builder hashes every compiled source for both; records `doc_sha256` at the freeze. |

Checked and found sound (no change):
- **The kill lines can kill.** A1: `wrong_v2` is used for every arm and every set; a repaired column that differs from the truth on any row, a differing registered query with a repair, and a half-repaired unit are each wrong; the 8 E1 half-swap fixtures score wrong (test). Text and code compared line by line: they agree. A null-episode repair is compared with the real new delivery, so any non-identity repair of an untouched column is wrong. A3 is one-sided against dcert-A. A4 reads D9 targets and silent Q-read O4.
- **The baselines are competent.** `naive` and `naive_t01` are E1's unchanged arms (`naive.rs`, `pipeline.rs` byte-identical to E1's freeze; 325/325 exact repairs in E1). `naive_guards` is the same best fit plus vocabulary, 30 informative witnesses and the incomplete-recode guard. No arm is weakened.
- **`NEAR_CONSTANT_TARGET`** is disclosed as added because of the hunt, before the freeze (section 3.5), with its fixture.
- **Calibration excludes H and h0.** `Ctx2::e1()` maps the E1 history to m2 -> m1; the frontier pool is m2 -> m1; `DATA_FILES` lists H, h0, m2, m1 only.
- **Reversed time order** is disclosed (section 2.1), including that h0 is not unseen.
- **Gates.** Wrapper and binary exit 4 without `APPROVED_e2a` (checked first); 5 on non-FROZEN status, params, code or data hash mismatch (test + checked on a scratch copy); cap, projection (exit 6), resume by job id; one holder of `/home/user/flyproj/.orchestra/cpucompute.lock`; `gpu.lock` / `cpu.lock` never named.

Remaining weaknesses (accepted, declared):
1. Every positive is injected; H -> h0 is retrospective and h0 is seen. PASS-A is a statement about one pair.
2. A1 at n of about 1,800 episodes with 0 wrong gives a one-sided 95% upper bound near 0.17%; it is not "never".
3. The amplified frontier cells are random cross-product replacements (answer 2).
4. `MIXED_REGIME` (new, constants 0.5 / 100 untested) can false-fire on untouched sparse or counter columns; one injected numeric column refused in every seed costs A3 about 7 points. This is the largest risk to PASS-A.

## MEAS-A: findings and fixes
| id | finding | fix |
|---|---|---|
| G1 | **M1 was rigged for success by construction**: positivity = "some field", and the scan counters are fields. The manifests show their non-NULL count going 243,205 -> 283,049 between a and b; any pair with a refresh would be positive whatever happens to the data. | `scans_n`, `unique_scans_n` excluded from positivity, totals, M2, N1 and the sample; still reported per field. Decided from their documented nature and post-mortem 1.2, before any measurement. |
| G2 | The strong form could be carried by a -> b alone (pooled ratio). | Also needs >= 200 U2 cells in a positive pair other than a -> b. |
| G3 | Same blind-sample defects as F3; `score` rewrote the sample at every call. | Same taxonomy fix; sample written once, refused if an adjudication already exists. |
| G4 | A broken or tiny join could be "positive" (n = 1,000, k = 5 passes the CP bound); a file without `rev` would silently make U2 = U1. | Pair validity: both version fields present, >= 100,000 unedited records; label INVALID-PAIR. |
| G5 | "Declared by `last_updated_t`" cannot be read without the base rate. | Counts of all unedited records with `last_updated_t` / `rev` moved are reported. |
| G6 | Two positive pairs ("sporadic") got the same label SUPPORTED as four. | SUPPORTED-RECURRENT / SUPPORTED-SPORADIC; "frequent" is not a licensed word for four pairs of one source. |
| G7 | 0.001, 3 of 4, 200 and 0.20 had one line of justification. | Justified in the text before data (section 5), including what is already known about h0 -> a and a -> b: the two unseen pairs decide. |
| G8 | Prep artefacts (dedup ties, duplicate nutrient entries) can create U1 cells. | Declared; not testable without raw files. |

Checked and found sound: **U1 / U1r / U2** are computed as defined (`last_modified_t` same; plus `rev` same; plus `last_updated_t` same; NULL-aware) and tested on
synthetic pairs (silent, declared, none, counters only). **What shows the changes were declared:** U2 / U1 < 0.20, i.e. `rev` or `last_updated_t` moved with at least
80% of the changed cells (label WEAK-FORM-ONLY-M2), read together with the base rate; OFF documentation saying so rewords the claim whatever the counts.
**MEAS-A cannot touch H:** its file list and pair list do not contain the holdout revision (test `the_runner_never_names_the_holdout`), and it opens files by explicit
name only. Gates as E2-A (exit 4 / 5 tested), cap 3,600 s, resumable per pair.

## Answers to the drafter's questions
1. **HEAVY_REVISION on counters = action in A2: yes.** The product promises "revisions never gate"; any REFUSE withholds the column and sets exit 20. Kept strict; the class split is descriptive.
2. **Amplification with rows of other products: acceptable as a noise stress, a validity threat if described as real revisions.** Counts for A1; licenses no robustness claim.
3. **A5 must require coverage outside the unsafe cells: yes** (>= 0.80 of naive+guards' exact repairs), plus >= 5 wrong repairs by naive+guards.
4. **E1-dcert on seed 1: enough** (no claim; cut to 48 specs). **Categorical mixed regime and query-effect audit: not required before the freeze**; declared non-goals that no claim may cite.
5. **MEAS-A positivity: CP lower bound alone**, plus the validity floor of 100,000 unedited records (which already implies >= 120 cells).

## Budgets
E2-A: cap 4 x 2,550 s = 2.83 CPU-h, wall <= 43 min; estimate 2.5 CPU-h (synthetic rates) / 1.75 CPU-h (E1 real rates). MEAS-A: cap 3,600 s, estimate 5-15 min.

## Reviewer priors (before any run)
E2-A: A1 clear 0.80, A2 clear 0.75, A3 clear 0.70, A4 clear 0.85; PASS-A 0.37, STOP-A 0.52, INSTRUMENT-INVALID 0.03, INCOMPLETE / over budget 0.08. A5 fires 0.75. A6 VOID 0.40 / SUPPORTED 0.25 / other 0.35.
MEAS-A: KILLED-M1-anecdote 0.43, WEAK-FORM-ONLY-M2 0.41, SUPPORTED-SPORADIC 0.07, SUPPORTED-RECURRENT 0.04, detector killed or adjudication open 0.03, INVALID-PAIR 0.02.
Weakest assumption: that a threshold of 0.1% of unedited records separates batch reprocessing from late edits and prep artefacts. What would falsify the reading: a positive pair whose U1 cells are spread evenly over all fields and kinds (noise), instead of concentrated in a few fields with one mechanical kind (an event).

## Not done by this review
No scored run, no approval file, no push. The owner (or orchestrator) creates `dcert/results/a/e2a/APPROVED_e2a` and `dcert/results/a/meas/APPROVED_meas_a`.

## Freeze record (2026-11-19)
- Threshold-lock commit `9867470`; both JSON twins then set to `FROZEN 2026-11-19 (threshold_lock_commit 9867470; ...)`.
- E2-A: `params_sha256` fce70f53..., `doc_sha256` 5c3cc48e..., 41 code files (`dcert_a.rs` 210dd080 = unchanged since the draft commit 6f7bd6c; `audit.rs` 8c9abc4f; `e2a/score.rs` 0b59d8cd), 4 data hashes from the manifests.
- MEAS-A: `params_sha256` 267d5c39..., `doc_sha256` 26032a08..., 39 code files (`meas/mod.rs` adec5705), 6 data hashes from the manifests.
- Gate checks after the freeze: both wrappers and both binaries exit 4 without the approval file; scratch copies with status THRESHOLD-LOCKED, one wrong code hash, or changed params exit 5; the frozen files
  with a scratch approval file in the scratchpad pass every gate and stop at the lock guard (exit 2, no job started). That last check computed the sha256 of the four E2-A data files, H included
  (bytes hashed, nothing parsed, same value as the manifest). The scratch approval files were deleted; no approval file exists in the repository.
- 109 synthetic tests green on the frozen sources.
