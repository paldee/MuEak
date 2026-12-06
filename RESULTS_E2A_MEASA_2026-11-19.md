# SCHEMA-DRIFT option A: results of E2-A and MEAS-A (2026-11-19)

Inputs (all read, none edited): `PREREG_E2A_DRAFT.md` + `prereg_e2a.json` (FROZEN at b32c819; deviations E2A-D1 cap 2,550 -> 3,000 s per shard, owner-approved, and
E2A-D2 TRY_CAST in the candidate/rival SQL, both in `dcert/DECISIONS.md` D-11 / D-12, design unchanged), `dcert/results/a/e2a/verdict_e2a.json`;
`PREREG_MEAS_A_DRAFT.md` + `prereg_meas_a.json` + `dcert/results/a/meas/verdict_meas_a.json`; priors in `reviews/FABLE_E2A_MEASA_REVIEW_2026-11-19.md`;
`hunt/HUNT_RESULTS.md`; `reviews/E1_POSTMORTEM_2026-11-19.md`. The answer-key files (`audit_sample_key.json`, `sample_key_meas_a.json`) were not opened.
Every number below is copied from the two verdict JSONs. Commit of the verdicts: 9dfeb57. Ledger: E361 (E1), E362 (E2-A), E363 (MEAS-A).

## 0. Summary
| item | result |
|---|---|
| E2-A label | **PASS-A** (complete, instrument valid; A1-A4 not triggered) |
| A1 wrong repairs by dcert-A (scorer v2) | **0** in 564 primary + 48 full-width + 1,014 frontier episodes + 5 null episodes |
| A2 action on untouched columns (null, strict) | 0 / 165 cells (CI 0 - 0.022) |
| A3 coverage vs naive tau 0.05 (primary) | 260/260 = 1.000 vs 260/260 = 1.000 (gap 0.0 points) |
| A4 | 0 of 48 D9 targets repaired; 0 of 28 Q-read O4 episodes passed silently |
| A5 (claim line) | **FIRED**: dcert-A kept only 0.567 (199/351) of the exact repairs of naive+guards in cells where no baseline is wrong (line 0.80) |
| A6 (audit claim) | **INCOMPLETE** (adjudication by a non-Claude model not yet written); measure: U1 records 10,462, all with `last_updated_t` moved; U2 = 0 |
| MEAS-A label | **KILLED-M1-anecdote** (1 of 4 pairs positive; frequency "anecdote"); M2 would also fire (U2 = 0); M3 INCOMPLETE |

Reviewer priors for comparison (before any run): E2-A PASS-A 0.37 (STOP-A 0.52), A5 fires 0.75; MEAS-A KILLED-M1-anecdote 0.43. The outcome is the modal one in both cases except that E2-A cleared.

## 1. E2-A
### 1.1 What was run
Test pair H -> h0 (OFF, 2026-08-26 -> 2026-09-23, 28 days; H never opened before the frozen run). Declared limits that stay attached to every number: the pair is retrospective (H is earlier than every revision
the design was informed by), h0 itself had been seen in E1, every positive is an injection, the frontier's extra revisions are random cross-product row replacements, and the plan was trimmed before data for the owner's
CPU-hour rule (primary 4 seeds, full-width and ablation 48 specs). Jobs: 1 audit, 5 null, 564 primary (141 specs x 4 seeds), 48 full-width, 48 ablation, 1,125 frontier jobs (1,014 in-algebra episodes tabulated; the
rest are no-op injections that the scorer excludes). Arms: dcert-A, naive tau 0.05, naive tau 0.01 ("naive-t01"), naive+guards (tau 0.05, >= 30 informative witnesses, vocabulary only, no margin test, no mixed-regime check).
Arm CPU time summed: about 8,660 s (2.4 CPU-h) in four shards.

### 1.2 Label and kill lines
**PASS-A.** Instrument valid: 52 D9 and 28 Q-read O4 episodes were testable, and every null episode had 2.2-2.3% of witnesses with a moved `last_modified_t` (>= 0.5% required), so real revisions were present in the null.

| arm | primary: wrong repairs | primary: coverage (in-algebra, n = 260) | full-width wrong (n = 48) | null: action on untouched cells (n = 165) | D9 targets repaired (primary, n = 48) |
|---|---|---|---|---|---|
| **dcert-A** | **0 / 564** (CI upper 0.0065) | **260 / 260 = 1.000** (CI 0.986-1.000) | **0 / 48** (upper 0.074) | **0 / 165** (CI 0 - 0.022) | **0 / 48** |
| naive tau 0.05 | 48 / 564 = 0.085 | 260 / 260 = 1.000 | 4 / 48 = 0.083 | 0 / 165 | 48 / 48 |
| naive tau 0.01 | 44 / 564 = 0.078 | 224 / 260 = 0.862 (CI 0.813-0.901) | 4 / 48 = 0.083 | 20 / 165 = 0.121 (ALERT on calcium, potassium, magnesium, ingredients_n in every seed) | 40 / 48 |
| naive+guards | 0 / 564 | 260 / 260 = 1.000 | 0 / 48 | 0 / 165 | 0 / 48 |

Other facts of the same run: dcert-A frontier wrong 0 / 1,014 (CI upper 0.0036); the null episodes repaired nothing (0 / 165, no wrong repair); the 48 primary and 4 full-width wrong repairs of naive tau 0.05 are all D9 gross-to-net x0.93 episodes (out of algebra; the naive fit accepts a vocabulary transform within tau);
naive tau 0.01 errs on the same D9 episodes plus calcium/iron swap half-repairs (a count of the latter was not extracted). On primary and full-width
dcert-A gives the same coverage as the naive best fit and the same as naive+guards on this pair; the whole difference is on the frontier (section 1.3) and on the out-of-algebra D9 cases (A4).
Ablation (no claim attached, 48 specs, seed 1): E1-dcert (the certificate pipeline) covers 19 / 24 = 0.79, makes 1 wrong repair (`saturated_fat_100g+fiber_100g` swap, 1 / 48) and acts on an untouched column in 48 / 48 episodes; dcert-A on the same records:
24 / 24 covered, 0 wrong, 0 action on untouched columns.

### 1.3 The frontier: the safety-coverage trade-off (core product evidence)
Design: witnesses subsampled to m in {20, 50, 100, 300, 1000}; extra revisions amplified to 0 / 5 / 20% of witness rows by **random cross-product replacement** (a row of another product edited between m2 and m1 stands in for the real row; unrelated to the true new value);
15 drift specs (D1, D2 x 4 including the two zero-heavy probes `vitamin_d`, `trans_fat`, D3, D4 x 2, D5 x 2, D6 x 4 including the probe swaps `trans_fat/vitamin_d`, `alcohol/vitamin_d`, D8), 5 seeds. Every entry is
repaired / covered (exact) / wrong. 1,014 in-algebra episodes. **A wrong repair here is a repair that differs from the truth on any row; "repaired - covered = wrong".**

| m | amp | episodes | dcert-A rep/cov/wrong | naive rep/cov/wrong | naive-t01 rep/cov/wrong | naive+guards rep/cov/wrong |
|---|---|---|---|---|---|---|
| 20 | 0% | 61 | 0 / 0 / 0 | 55 / 49 / 6 | 46 / 43 / 3 | 0 / 0 / 0 |
| 20 | 5% | 61 | 0 / 0 / 0 | 43 / 35 / 8 | 36 / 30 / 6 | 0 / 0 / 0 |
| 20 | 20% | 62 | 0 / 0 / 0 | 20 / 8 / 12 | 17 / 3 / 14 | 0 / 0 / 0 |
| 50 | 0% | 65 | 11 / 11 / 0 | 62 / 58 / 4 | 47 / 46 / 1 | 36 / 36 / 0 |
| 50 | 5% | 65 | 7 / 7 / 0 | 49 / 44 / 5 | 18 / 14 / 4 | 25 / 25 / 0 |
| 50 | 20% | 67 | 0 / 0 / 0 | 18 / 3 / 15 | 4 / 1 / 3 | 0 / 0 / 0 |
| 100 | 0% | 66 | 28 / 28 / 0 | 66 / 61 / 5 | 61 / 57 / 4 | 41 / 41 / 0 |
| 100 | 5% | 66 | 13 / 13 / 0 | 48 / 44 / 4 | 7 / 3 / 4 | 26 / 26 / 0 |
| 100 | 20% | 67 | 0 / 0 / 0 | 15 / 4 / 11 | 1 / 0 / 1 | 0 / 0 / 0 |
| 300 | 0% | 69 | 39 / 39 / 0 | 69 / 69 / 0 | 66 / 64 / 2 | 62 / 58 / 4 |
| 300 | 5% | 69 | 22 / 22 / 0 | 49 / 49 / 0 | 4 / 3 / 1 | 42 / 38 / 4 |
| 300 | 20% | 71 | 0 / 0 / 0 | 8 / 4 / 4 | 0 / 0 / 0 | 3 / 1 / 2 |
| 1000 | 0% | 75 | 52 / 52 / 0 | 75 / 75 / 0 | 71 / 69 / 2 | 75 / 75 / 0 |
| 1000 | 5% | 75 | 29 / 29 / 0 | 54 / 54 / 0 | 4 / 2 / 2 | 54 / 54 / 0 |
| 1000 | 20% | 75 | 0 / 0 / 0 | 8 / 3 / 5 | 0 / 0 / 0 | 8 / 3 / 5 |


Aggregates over the table (repaired / covered / wrong; the table's column order is naive, naive-t01, naive+guards):

| slice | episodes | dcert-A | naive | naive-t01 | naive+guards |
|---|---|---|---|---|---|
| all | 1,014 | 201 / 201 / **0** (0.198) | 639 / 560 / **79** (cov 0.552, wrong 0.078) | 382 / 335 / **47** (cov 0.330, wrong 0.046) | 372 / 357 / **15** (cov 0.352, wrong 0.015, CI 0.008-0.024) |
| amp 0% | 336 | 130 / 130 / 0 | 327 / 312 / 15 | 291 / 279 / 12 | 214 / 210 / 4 |
| amp 5% | 336 | 71 / 71 / 0 | 243 / 226 / 17 | 69 / 52 / 17 | 147 / 143 / 4 |
| amp 20% | 342 | 0 / 0 / 0 | 69 / 22 / 47 | 22 / 4 / 18 | 11 / 4 / 7 |
| m = 20 | 184 | 0 / 0 / 0 | 118 / 92 / 26 | 99 / 76 / 23 | 0 / 0 / 0 |
| m = 50 | 197 | 18 / 18 / 0 | 129 / 105 / 24 | 69 / 61 / 8 | 61 / 61 / 0 |
| m = 100 | 199 | 41 / 41 / 0 | 129 / 109 / 20 | 69 / 60 / 9 | 67 / 67 / 0 |
| m = 300 | 209 | 61 / 61 / 0 | 126 / 122 / 4 | 70 / 67 / 3 | 107 / 97 / 10 |
| m = 1000 | 225 | 81 / 81 / 0 | 137 / 132 / 5 | 75 / 71 / 4 | 137 / 132 / 5 |

(The aggregate rows for the "all" line give coverage and wrong totals from `arms.*.frontier`; the others are sums of the frontier table.)

**Reading (no more than the numbers say).**
1. dcert-A made 0 wrong repairs in 1,014 frontier episodes; the naive best fit made 79 (7.8%), naive tau 0.01 made 47 (4.6%), and even naive+guards made 15 (1.5%). All 15 of the guards' wrong repairs are the two zero-heavy swap probes
   (`trans_fat/vitamin_d`, `alcohol/vitamin_d`), at m = 300 and 1,000 (guards made 0 wrong at m <= 100 because the 30-witness floor refuses there), i.e. a confusable-pair swap fits within tau although it is the wrong swap.
   Naive-family wrong repairs concentrate in amp 20%: at 20% random revisions the naive best fit is wrong in 47 episodes and right in 22.
2. The price is coverage: 201 / 1,014 = 0.198 for dcert-A against 0.552 (naive), 0.330 (naive-t01) and 0.352 (naive+guards). Against the safest baseline (naive+guards) dcert-A covers 156 fewer episodes in exchange for 15 fewer
   wrong repairs, roughly ten forgone exact repairs per wrong repair avoided.
3. dcert-A abstains entirely at m = 20 (0 / 184 repaired), and at amp 20% at every m (0 / 342). At amp 5% it repairs 71 / 336; at amp 0% 130 / 336. At m = 1,000 and amp 0% it repairs 52 / 75 where naive+guards repairs 75 / 75 and is right in all 75 (0 wrong there):
   in that cell the refusals are pure cost.
4. On the frontier dcert-A acts (mostly REFUSE) on untouched columns in 1,007 / 1,014 episodes, naive 512, naive-t01 822, naive+guards 512: this is the subsampled witness set, not the A2 test (A2 is the full-width null, 0 / 165). It is reported because it shows what the refusals look like when witnesses are scarce.
5. Limits: the amplification is arbitrary, not adversarial and not realistic (section 1.1); the probes were chosen from the seen pair a -> b (declared in the prereg); one source; the table is one retrospective pair of injections.
   It is a measured trade-off curve for these conditions. It is not a rate for real drift.

### 1.4 A5 fired: what claim it removes
Rule (frozen): A5 fires if naive+guards has < 5 wrong repairs on the frontier (it has 15: not this clause), or dcert-A abstains in < 0.80 of the cells where some baseline arm is wrong (it abstained in 103 of 105 such cells and was right in the other 2: coincidence 0.981, wrong 0: not
this clause), or dcert-A is wrong in one of them (0), **or dcert-A covers < 0.80 of the cells that naive+guards repairs exactly and where no baseline arm is wrong. Retained coverage 199 / 351 = 0.567 (line 0.80): this clause fired.**
In the 909 cells where no baseline is wrong, dcert-A refused 710 (0.781, descriptive). Of the 351 of them that naive+guards repairs exactly, dcert-A repaired 199 and gave up 152.
What A5 removes: the claim that the margin rule is "free" safety, i.e. that it refuses only where a baseline is wrong. It does not: dcert-A is too conservative where the plain guards are right, and the empirical half of claim (b)
(that the refusal rule, as built, is the minimal one). By the prereg the rule "ships as plain guards": the part of dcert-A that earns its keep against naive+guards is (i) the margin test on the zero-heavy swap probes (all 15 guards failures) and
(ii) no other advantage over naive+guards is visible in this experiment (naive+guards also repairs 0 / 48 D9 targets). A5 does not stop the product, and A1-A4 stand.

### 1.5 A6 (audit) on H -> h0: INCOMPLETE; the measure
Registered measure (not a pass/fail line; `scans_n` and `unique_scans_n` excluded): 715,588 unedited records, of which **10,462 (1.46%) have at least one changed cell on a record whose `last_modified_t` did not change** (68,405 cells).
**All 10,462 have `last_updated_t` moved (share 1.0); U2 (cells on records where `last_modified_t`, `rev` and `last_updated_t` are all unchanged) = 0.** On this pair OFF's second clock declares every change that the edit clock does not.
Kinds of the cells (detector): null_backfill 23,214; other 25,226; null_out 9,048; recount 7,848; precision_change 2,247; recode 817; constant_factor 5. Named-pattern coverage 0.631 (< 0.70 line).
The adjudication of the blind sample by a non-Claude model is not in the repository (`adjudication_e2a.json` absent): the label stays INCOMPLETE and no claim is made. By the letter of the rule (>= 200 cells, pattern coverage >= 70% AND adjudicated agreement >= 0.80)
the audit claim cannot reach SUPPORTED on this pair even with a perfect adjudication, because coverage is 0.631; I report this as my reading, the verdict code does not apply it. What the measure does show: no undeclared change on this pair in the strong sense
(U2 = 0), and a rate of 1.46% of unedited records with value changes that a consumer who tracks only `last_modified_t` would not see. Post hoc and outside MEAS-A (H is excluded from MEAS-A by design): by MEAS-A's positivity rule that would very likely count as a fifth, positive pair (not computed per field); it is not part of any frozen line and counts as nothing.

## 2. MEAS-A
Four consecutive OFF pairs, all valid (>= 100,000 unedited records, both version fields present), unit = pair; counters excluded.
| pair | gap | unedited records | U1 records (share of unedited) | U1 cells | U1 records with `last_updated_t` moved | U2 cells | positive (CP lower bound >= 0.001 on some field) |
|---|---|---|---|---|---|---|---|
| m2 -> m1 | 31 d | 696,756 | 656 (0.094%) | 4,427 | 656 | 0 | no |
| h0 -> a (seen in E1) | 28 d | 725,440 | 127 (0.018%) | 450 | 127 | 0 | no |
| a -> b (discovery pair) | 27 d | 735,448 | 19,371 (2.63%) | 105,634 | 19,371 | 0 | **yes** |
| b -> c | 1 d | 746,427 | 0 | 0 | 0 | 0 | no |
Pooled: U1 cells 110,511 (positive pairs 105,634), U2 = 0, kinds null_backfill 43,681, other 28,671, precision_change 15,301, recount 10,437, null_out 10,510, recode 1,906, constant_factor 5; null fill share 0.490 (N1 not fired, so this is not only completeness fill).
**Label KILLED-M1-anecdote, frequency "anecdote" (<= 1 of 4 pairs positive; 3 are needed for "recurrent").** The one positive pair is the discovery pair, which cannot confirm itself. Of the two pairs that were unseen (m2 -> m1, b -> c) neither is positive.
M2 (declared by other version fields) fires too: U2 = 0 against U1 = 105,634 in positive pairs, and the 100% of U1 records that have `last_updated_t` moved show OFF declared every change in a clock the edit-clock consumer does not read. Base rate (reading rule iii): on a -> b `last_updated_t` moved on
112,253 of 735,448 unedited records (15.3%) and `rev` on 0; the 19,371 U1 records are 17.3% of those. So the field does localise changes better than chance (all changed records carry it) but also marks 83% of its movements as touched-without-changed-value.
M3 (detector adjudication) INCOMPLETE (no `adjudication_meas_a.json`). The label would not change: M1 comes first in the order of evaluation.

## 3. What the line can now claim, and what it cannot
Can claim (scope in brackets; wording limits are the preregs'):
1. [E2-A, locked wording, prereg section 8] "On one retrospective OFF pair, with injected drifts, dcert-A made no wrong repair in 1,631 episodes (upper end of the two-sided 95% Clopper-Pearson interval: primary 0.65%, frontier 0.36%; the prereg asks for the one-sided bound, which is lower), acted on 0% of untouched columns of that pair
   (CI 0 - 2.2%) and kept naive coverage within 5 points (equal on the primary set)." (Episodes: 564 + 48 + 1,014 + 5.)
2. [measured trade-off, one pair, injected drifts, random cross-product amplification] In the few-witness / heavy-revision regime best-fit explainers repair wrongly at 1.5% (naive+guards), 4.6% (naive-t01) and 7.8% (naive) of episodes, dcert-A at 0 of 1,014, at the price of covering 19.8% against
   35.2%, 33.0%, 55.2%. The wrong repairs of the strongest baseline are confined to confusable-pair swaps (zero-heavy columns), at larger m.
3. [E2-A, A4] No gross-to-net x0.93 target was repaired by dcert-A (0 / 48 primary, 0 / 4 full-width); the naive best fit repaired all of them wrongly (48 / 48 primary).
4. [E1 + E2-A, negative, locked] The certificate pipeline of E1 is not a usable product (false quarantine 157 / 165 = 0.95; coverage 12 / 325); a best-fit explainer with named refusals cleared its pre-registered kill lines on one retrospective pair (item 1).
5. [MEAS-A] In OFF, on four consecutive revision pairs, value changes on records whose `last_modified_t` did not change were large in one pair (a -> b: 2.63% of unedited records), tiny in two and absent in the 1-day pair; in the one large pair and in the E2-A pair all such records have `last_updated_t` moved.
6. [hunt, previously established] One independently adjudicated real wrong repair by the naive arm exists (ROR v1.45.1 -> v1.45.2 `types <- ror_display_lang`, a recode onto a 99.88% constant column; identity conflict 15.5%); a rate cannot be claimed.

Cannot claim:
- That dcert-A is "safe on real drift" (no real drift is in the E2-A test; every positive is injected), prospective, or beyond OFF. That is the preregistered limit.
- That the margin rule is free or minimal (A5 fired); that dcert-A beats naive+guards on coverage (it is lower on the frontier, equal on the primary set); a mixed-regime check for categorical or date columns, or an effect of audit findings on registered queries (declared non-goals).
- Claim (a): "undeclared upstream reprocessing is frequent and detectable" is dead in both forms. 1 of 4 pairs is the anecdote line; "frequent", "common" and any prevalence are not licensed; and with U2 = 0 the changes are declared in `last_updated_t`, so "undeclared" is the wrong word
  except for consumers that read only `last_modified_t`. Nothing was tested about why values changed (no changelog read); that these are upstream reprocessing is not shown. Not an academic claim; at most one OFF case study.
- An audit claim (A6 INCOMPLETE; coverage 0.631 below its line); a statement about any second source (not measured); a detector accuracy (M3 INCOMPLETE).
- The 1.46% rate of H -> h0 as a result (post hoc, not in the frozen set).
- Claim (c) as a rate; the ROR case is one case, one source, the naive arm, a degeneracy and not a unit/scale/swap case.
- Novelty: the fit class is prior art (Affidavit, Explain-Da-V; NOVELTY_AUDIT_2026-11-18.md); the refusal-with-named-classes tool and the trade-off curve are not found in prior work at search level only.

## 4. What next (options only; the owner decides)
| option | what | honest odds | cost |
|---|---|---|---|
| 1. Product + thesis artefact | package dcert-A (CLI, report, docs, the E1 negative, the frontier curve and the MEAS-A case study) as the project's deliverable; write the thesis around "safe-by-default repair with named refusals" and the measured trade-off | usable thesis tool 0.75 (Fable, PLAN_A; E2-A cleared); passes as a final-year project: high; indexed journal from this alone: 0.15-0.25 (novelty low, one source, injected drifts) | low: write-up, docs, a few days |
| 2. Focused paper "when is auto-repair unsafe: the few-witness frontier" | the frontier (m x revision rate), the zero-heavy swap/scale probes, the ROR real case, A5's lesson that guards recover most of it; needs a second source with real revisions (ROR, FDC) and at least a few more real cases (the hunt found 1), plus a published-explainer baseline (Explain-Da-V not installable in 1 h) and real (not random) revisions | any indexed journal 0.30-0.40 if two more real cases or a published baseline are found; Q1 0.10-0.15; fails if only the naive arm is ever shown to err | medium-high: 2-4 weeks, new data, new prereg, a baseline install |
| 3. Stop the academic track | keep dcert-A, the evidence and kb records as is; no further experiments | 0 further cost; leaves claim (a) dead and (b), (c) unrun | none |
Not ranked here. Whatever is chosen, the hard blocks are the same: the two adjudications (A6, M3) are still owed by a non-Claude model, and any new claim needs its own prereg.
