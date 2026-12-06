# E1 post-mortem: why `dcert` got STOP, what survives, what to build next (2026-11-19)

Author: line lead (Fable). Inputs: `PREREG_E1_DRAFT.md` + `prereg_e1.json` (FROZEN, deviation E1-D1), `dcert/results/e1/verdict_e1.json`,
`dcert/results/e1/episodes.s*of4.jsonl` (1,052 records), `dcert/DECISIONS.md`, `dc-engine/src/{pipeline,stats,naive}.rs`, `dc-cli/src/e1/score.rs`.
**Everything in sections 1 and 3 beyond the verdict numbers is POST-HOC** (computed after the label was known, from the raw episodes and, where
marked [P-data], from two small read-only queries on `dcert/data/e1/off_{h0,a,b}.parquet`, buckets 0-1 unless stated, run under `cpucompute.lock`).
Post-hoc findings explain; they prove nothing and are listed in section 4.0 as contamination for any E2. No E2 was run. No code was changed.

## 0. The result in one paragraph
Label STOP by two kills. KILL-3: false quarantine on real untouched columns 157/165 = 0.95 (threshold 0.25). KILL-5: the naive best-fit explainer
(tau 0.05) repaired 325/325 in-algebra drifts with 0 wrong repairs, 0 repairs on untouched columns and 0/240 out-of-algebra repairs, against dcert's
12/325 (0.037); tau 0.01 gives 280/325. dcert made no wrong repair, but it also made almost no decision: **every one of the 705 injection batches
ended QUARANTINE** (`dcert.batch`), batch-level coverage 0/325. Its "safety" in E1 is the safety of a tool that says no to everything.

## 1. Root cause (from the raw episodes)

### 1.1 One clause did all the refusing: the natural-revision envelope ("explained" clause)
Acceptance in `pipeline.rs` l.292-294: a hypothesis is consistent iff `conf_held <= allowed(m/2, rho+)` and `conf_all <= allowed(m, rho+)`, where
`allowed` = 99% quantile of Bin(m, rho+) and rho+ = Clopper-Pearson 95% upper bound of the identity-conflict rate on the calibration pair h0 -> a.
Classification of the 325 in-algebra targets by `dcert.diag` (post-hoc):

| outcome | n | evidence in the record |
|---|---|---|
| covered (REPAIR, exact) | 12 | all on `nutriscore_grade` (9: seeds 1, 3, 4) and `nova_group` (3: seed 1) |
| refused: true transform found but its conflicts exceed `allowed` | 172 | diag "no member of the transform algebra explains the witnesses (best partial: <the injected transform> with c/m conflicts)" |
| refused: same cause on a renamed column, printed as "dropped" | 131 | D1/D8 diag "absent from the new delivery and no other column explains it"; ablation `no_envelope`/`no_coverage` do not change it |
| refused by the mixed-regime check | 10 | `created_date` (D1 x5, D3 x5): "median year differs between non-witness and re-delivered rows" |
| refused by coverage / uniqueness / replay clauses | **0** | ablation `no_coverage` = identical to full dcert on seed 1 (6/65 both); no "coverage clause failed" diag anywhere |

For the 200 targets whose diag carries the count, the best partial **is the injected transform** and its conflict rate is small: median 0.60%,
87.5% below 1%, max 1.7%. It misses `allowed` by a factor of median 1.52 (min 1.02, max 3.2). Example `inj|D2_scale|sugars_100g|s2`:
scale 10^3 with 376/75,143 conflicts (0.50%); rho+ = 0.00347 allows about 298. The naive arm accepts the same hypothesis (rate <= tau) and is exact.
Per family this is uniform: D2 0/60, D8 0/60, D6 0/30, D3 0/5 are all envelope (D3: mixed-regime) refusals; D1/D4/D5 4/80, 4/15, 4/75 are the
categorical columns above. Half of the non-covered targets show `target = PASS` only because Q does not read them ("uncertified" pass); not coverage.

### 1.2 Why the envelope was wrong: the revision rate is not stationary, and the tolerance was binomial-thin
Null episodes (`dcert_all.cols[].rho` vs `naive.cols[].rate`, the observed identity-conflict rate on a -> b, same m):
- observed / rho+ : **median 2.17**, above 1 in 93.5% of the 155 cells with a rate (range 0-4.1). Seed 1: `energy_kcal_100g` rho+ 0.00339, observed
  0.00652 (984 conflicts, allowed 564); `calcium_100g` 0.00372 vs 0.01214; `ingredients_n` 0.00469 vs 0.01595.
- At m = 150,812 the binomial allowance is rho+ x m plus about 10%. A month-to-month change of the revision rate above ~10% quarantines the column.
  The model "next month's revisions ~ Bin(m, last month's rate)" has no over-dispersion term; with large m it is a hair trigger.
- The 8 PASS cells are exactly the cells with ratio <= 1.1 (`trans_fat_100g` x5 at 0.53-0.65, `nutriscore_grade` s1/s3, `energy_kj_100g` s2).
- Post-hoc what-if: multiplying rho+ by 2 / 3 / 5 would pass 77 / 106 / 155 of 165 cells. No constant fixes it cheaply, and any constant chosen
  now is tuned on the test pair.

Decomposition of the 157 false quarantines: 142 = rate above envelope (above); 10 = `scans_n`, `unique_scans_n` (rho+ 0.0002, the naive arm ALERTs
too; [P-data] 11.6% of witnesses changed: a real counter refresh); 5 = `created_date`, 0 conflicts, quarantined by the mixed-regime check because
fresh rows are newly created products, so their median year legitimately differs from the witnesses (a design error of that check for monotone
columns; it also quarantines `created_date` as an untouched column in 690/705 injection episodes). Registered-Q mode: 43/165 = 0.26 overall but
43/45 on the 9 columns Q reads; the lower figure is dilution by unread columns, not a better behaviour.

### 1.3 [P-data] The a -> b pair contains a real upstream change the calibration pair did not have
Identity conflicts on witnesses whose `last_modified_t` is unchanged (nobody edited the record), buckets 0-1:

| column | h0 -> a: conflicts / on unedited rows | a -> b: conflicts / on unedited rows |
|---|---|---|
| energy_kcal_100g | 466 / 4 | 984 / 444 |
| fat_100g | 421 / 4 | 805 / 327 |
| calcium_100g | 514 / 6 | 1,831 / 1,409 |
| ingredients_n | 654 / 0 | 2,405 / 1,687 |
| monounsaturated_fat_100g | 543 / 9 | 1,902 / 1,457 |
| nutriscore_grade | 503 / 0 | 604 / 178 |

Same pattern in all ten buckets for `fat_100g` (h0 -> a: 0-3 per bucket on unedited rows; a -> b: 144-187). Witness-touched share is flat (2.13% vs
2.24%), so contributors did not edit more; **values moved on records nobody edited**. Samples: `energy_kcal` 423.0 -> 423.0769, 417.0 -> 416.6667
(stored precision changed); `ingredients_n` 12 -> 9, 25 -> 17 (recount); `monounsaturated_fat` NULL -> value on 1,703 rows (filled in). About 1.9% of
unedited records (2,852/147,433) changed in at least one of four columns checked. Interpretation, **UNVERIFIED**: server-side reprocessing between
2026-10-21 and 2026-11-17 (no changelog checked; `last_modified_t` may not be the right version field). Consequences: (a) roughly half of the
"natural revision" excess that killed dcert is a real, partial, out-of-algebra upstream change; the envelope *detected* it, and the product then did
the useless thing (quarantine all, explain nothing); (b) the naive arm passed it silently under identity; (c) neither tool reported it.
By the prereg these columns are still "real untouched columns" (adjudication rule (M) needs >= 50% changed rows; here <= 2%), so KILL-3 stands.

### 1.4 Why the naive explainer was just as safe
E1 was an easy regime for a best fit: about 75,000 witnesses per column, injections applied cleanly to every row, one transform per column, a true
hypothesis with <= 1.7% conflicts and every rival near 100%. With that margin tau = 0.05 cannot pick a wrong member of the algebra, and uniqueness,
coverage and replay have nothing to decide (they refused 0 times). The reviewer's prior said so (KILL-5 0.40, STOP 0.52, prereg section 11).
What was *not* predicted is the size of KILL-3 (prior 0.20): the calibration month under-stated the test month by 2x.

### 1.5 Two discrepancies to record (not buried)
- **Scorer vs prereg wording, KILL-2.** Prereg: wrong repair = "some column is REPAIR and the eval view differs from the truth under Q". Scorer
  (`score.rs` l.44): `target == "REPAIR" || repaired_untouched > 0`, where a two-target episode is REPAIR only if both targets are. Two episodes,
  `inj|D6_swap|energy_kcal_100g+energy_kj_100g|s2` and `|s3`, have one target repaired (`energy_kj <- energy_kcal via identity`, 439 and 465
  conflicts, inside kj's wider rho+ 0.0057), the other quarantined, and `q_equal = false`. Read literally the prereg counts them (KILL-2 would
  fire); in substance the repaired mapping is the correct inverse and the Q difference comes from the unrepaired sibling. The label is STOP either
  way. It must be reported as "0 by the scorer; 2 partial-swap repairs by the literal text", and it shows a real product hazard: half-repaired swaps.
- **Naive arm, same pattern:** `naive_t01` repairs one side of calcium/iron swaps in 5 primary + 1 full-width episodes (`q_equal` true only because
  Q does not read them, `table_equal` false).

## 2. What the result means
- **Dropped, as the plan prescribes (PRODUCT_PLAN KILL-5, P2):** the mechanism claim "the safety contract (envelope + coverage + uniqueness modulo Q +
  replay) is what makes auto-repair safe". On this pair it added no safety event and removed 96 points of coverage.
- **Dropped (KILL-3; plan P1 says > 50% = "gate unusable as a default, ship as an explainer + report only"):** dcert as a default gate on revisable feeds.
- **Not established either way:** dcert's 0 wrong repairs, 0/240 out-of-algebra repairs and 0 silent passes. A tool that quarantines 705/705 batches
  scores these trivially; they are not evidence for the contract.
- **Survives, with scope:**
  1. Closed-form witness fits + exact scaled-integer comparison work on real data: 325/325 exact repairs (Q and strict table equality) by the naive
     arm, which reuses dcert's own generators. That is the prior-art layer (Affidavit / Explain-Da-V class), now measured on one real pair.
  2. E0 60/60, and on E0 the naive arm makes 5/5 wrong repairs on D9 (gross -> net, `secondary.e0_naive_wrong_repairs`).
  3. Two refusal rules separate dcert-style logic from the best fit, **on injected families we designed and that R-01 excluded from KILL-5 in
     advance**: non-vocabulary affine fits (naive repairs D9 targets 60/60 on OFF, `q_equal` false on all 30 Q-read ones) and mixed regime (naive
     passes O4 60/60; silent and wrong on 30/30 Q-read; `silent_q_read_positives` 30/375). Evidence scope: injected only.
  4. Controls valid (self-pair all PASS; unpaired QQ cannot tell D9 from H1; touched share ~0.022), so the instrument is sound and the negative is real.
  5. The envelope as a *detector* noticed a real upstream change (1.3). As a *gate* it failed.

## 3. Is there a regime where certification should matter?
A best fit makes a **wrong repair** only when a wrong member of its hypothesis class fits about as well as the right one, or when the right answer
is outside the class but something inside fits. Candidate regimes, with what E1 says:

| regime | mechanism of naive failure | status after E1 |
|---|---|---|
| definition change that looks like a unit (x0.93, tax in/out) | fit is perfect, repair undoes a real change | **seen**: D9 (injected) on OFF and E0. One vocabulary rule fixes it; no certificate needed |
| partial / mixed-regime drift (new rows only, one source system only) | witnesses say identity | **seen**: O4 (injected). One check fixes it, but ours false-fires on monotone columns (1.2) |
| real level change in the same batch as drift (H1 + D2) | none for a *paired* fit: witnesses are the same facts, so real repricing of new rows does not touch the fit | not a certification regime; it is exactly why witnesses work. Only unpaired methods fail here |
| ambiguous transforms: x100 vs x1000 with few / zero-heavy witnesses; swaps of near-identical columns; recodes with few categories or equal frequencies | two hypotheses within noise | **not exercised**: E1 had m ~ 75k and distinct columns. Untested, plausible only at m in the tens |
| heavy natural revisions (10-50% of witnesses) | right hypothesis exceeds tau; a coarser wrong one may win | not exercised: E1 max was 1.7%. `naive_t01` lost coverage, never correctness |
| few witnesses (small overlap window, append-mostly feeds) | chance fits | not exercised |

**Real, non-injected cases found so far: none where a best-fit explainer makes a wrong repair.** What real data did show: (i) OFF a -> b, a silent
partial upstream change (1.3) that is out of algebra for both tools, where the right output is a report, not a repair; (ii) TLC, real schema
evolution (`airport_fee -> Airport_fee`, retyped columns; `tlc_schema_diff.json`) but no row key, so no witness method applies, and a case-only
rename needs no certificate. The friend's landscape and our evidence ledger document that drift *happens*; they contain no documented incident of an
auto-repair tool applying a plausible but wrong transform. **So the premise "production feeds need certified repair because best-fit repair is
unsafe" has no real-data support today. It is weak.** The premise that survives is narrower and more ordinary: teams need drift *explained and
attributed* quickly (what changed, on which rows, is it a representation change or a real revision, does it move my reports), with a small set of
hard refusals. A bounded hunt (section 5) can still look for real ambiguous cases; if it finds none, stop looking.

## 4. Redesign options

### 4.0 Declared contamination (anything E2 must not pretend it did not know)
K1 a -> b revision rates are about 2x h0 -> a, for nearly all columns. K2 40-77% of a -> b conflicts sit on rows with unchanged `last_modified_t`
(precision change, `ingredients_n` recount, filled nutrients, scan counters refreshed). K3 the mixed-regime date check false-fires on `created_date`.
K4 naive tau 0.05 covers 325/325; fails only on D9 and O4. K5 the true hypothesis had <= 1.7% conflicts everywhere, rivals near 100%. K6 only
`nutriscore_grade`, `nova_group`, `trans_fat_100g` passed the envelope. K7 all ten prepared buckets (0-9) of a -> b were used; **no unseen OFF rows
remain in the downloaded files**. Therefore: no numeric threshold may be chosen from a -> b; thresholds must come from a rule fixed in text or from the
calibration side only; a -> b may be reused only as a regression check labelled "seen"; the confirmatory test pair must be different (below).

**Test pairs available without new raw downloads:** (T1) h0 -> a used as the *test* pair with no history (never scored; only its conflict rates were
used for rho+ and the 10-column table in 1.3 is declared); (T2) h0 -> b, a 55-day pair (composite, contains K2). **Cleaner:** (T3) one newer OFF
snapshot c for b -> c, about 0.37 GB of range reads (owner approval; outside "reuse only"). All E2 variants: 4 shards, <= 2 h CPU, same harness, same
injector, same seeds rule, frozen prereg + Fable review before any scored run.

### Option A (recommended): pivot to a safe-by-default explainer + audit report ("dcert explain")
- **Changes.** Decision rule = best fit with explicit refusals instead of a certificate: (1) identity is the default: PASS when identity is the best
  hypothesis; revisions never gate, they are *reported* (rate vs history as a warning, with the over-dispersion shown); (2) REPAIR when the top
  in-vocabulary hypothesis has conflict rate <= tau **and** a margin over every non-Q-equivalent rival (rule fixed in text, e.g. rival rate >= 10x
  top and >= top + 0.20); (3) refuse on detected ambiguity (two rivals inside the margin), non-vocabulary fits (D9 class: diagnose, never apply),
  mixed regime (check restricted to non-monotone columns, or to the fitted transform's residual on fresh rows), informative witnesses < m_min, and
  **partial multi-column repairs** (a swap is repaired as a unit or not at all; fixes 1.5); (4) audit report per column: conflicts split by "row
  version changed / unchanged" when a version column is declared, the top change patterns on unchanged rows (precision, factor, NULL fill), and the
  effect of the unexplained residual on each registered query. The envelope survives only as a reported statistic.
- **Claim.** A tool claim, no mechanism claim: "repairs in-vocabulary representation drift exactly when the evidence is unambiguous, refuses a
  listed set of situations, and reports the rest". Novelty is low (prior-art layer + engineering); the contribution is a working Rust tool and a
  measured negative result about certification.
- **E2-A (kill test).** Pairs T1 (primary) and T2; T3 if approved. Same 13 families and seeds; plus a **stress frontier** fixed in advance:
  witness subsampling m in {20, 50, 100, 300, 1000} x revision amplification (extra row-level edits copied from real revised rows at 0 / 5 / 20%).
  Baselines: naive tau 0.05 and "naive + guards" (tau 0.05, m_min, vocabulary-only). KILL-A1 any wrong repair (literal prereg wording, partial
  repairs included). KILL-A2 false quarantine on null columns > 10% (strict ALL). KILL-A3 coverage < naive - 5 points at full m. KILL-A4 D9 target
  repaired or O4 silent > 0. **KILL-A5 (premise test):** if "naive + guards" also has 0 wrong repairs over the whole frontier, the ambiguity/margin
  logic is unproven: ship it only as plain guards, claim nothing for it. PASS = A1-A4 clear.
- **Odds (my priors):** A1-A4 clear 0.70; margin logic shows any advantage over naive + guards (A5 not fired) 0.25; K2-type change reported on T2 0.8.

### Option B: keep certification, repair the envelope
- **Changes.** Replace `conflicts <= Bin quantile at rho+` by a noise-tolerant test: (i) over-dispersed envelope (beta-binomial or a multiplicative
  band estimated from >= 3 history pairs; we have one, so this needs two more old snapshots, about 0.7 GB); (ii) per-column tolerance from the
  rounding quantum so precision changes are "equal"; (iii) **Q-materiality**: a hypothesis is certified when the unexplained residual, replayed on
  witnesses, moves no registered-query cell by more than eps (fixed, e.g. 0.1%); revisions below materiality do not gate.
- **Claim.** "Certified = explained up to a residual with bounded effect on the registered queries." The mechanism claim returns only if a
  pre-declared safety event separates it from naive + guards on **non-injected** data.
- **E2-B.** Same pairs and frontier. Kills: false quarantine > 10%; coverage < 70% or < naive - 5; any wrong repair; and the vacuity kill unchanged
  (KILL-5, one-sided). Mechanism claim allowed only with scope "real-revision material".
- **Odds:** usable (first three kills clear) 0.50; beats naive + guards on a real-data event 0.10-0.15. Costs a download and more code for a claim
  that most likely dies the same way. (iii) is worth keeping as a *report line* inside Option A at no claim cost.

### Option C: change the product to a silent-upstream-change auditor
- **Changes.** Drop repair as the headline. Given two deliveries, a key and optionally a version column: attribute every changed cell to "declared
  edit" vs "undeclared change", mine patterns of undeclared changes (precision, constant factor, recount, NULL fill, counter refresh), rank by
  query impact, gate only on impact. Repair of in-vocabulary drift stays as a feature (Option A's rule).
- **Claim.** "Finds and characterises value changes on records the supplier did not declare as edited." Motivated by a real observation (1.3).
- **E2-C.** Needs T3 (b -> c) because a -> b is seen. Prediction registered in advance: on h0 -> a the tool reports < 0.1% undeclared changes per
  column (declared K2 knowledge, a regression check); on b -> c, for the top-5 reported patterns an independent agent looks for a dated public OFF
  source; KILL-C if the version-column split is not meaningful on OFF (documentation shows `last_modified_t` is not the edit clock) or if 0 of 5
  patterns can be tied to a documented change and they are not reproducible on a second bucket set.
- **Odds:** technically works 0.75; evidence that it is *new* 0.15 (row-level diff tools exist: Data-Diff class; a novelty check is required before
  any claim); useful to the friend as a thesis artefact 0.6.

## 5. Recommendation (plain)
Stop defending the certificate. E1 says, on real data, that a simple best-fit repair was exact every time and that our safety contract only got in
the way; the one thing our extra machinery did well was to notice that the supplier silently reprocessed data, and then it reacted badly. Build
Option A and fold Option C's report into it: one Rust tool that explains and repairs unambiguous representation drift, refuses a short named list of
cases (definition change, mixed regime, ambiguity, too few witnesses, half-repaired swaps), and prints an audit of undeclared changes with their
effect on the registered queries. Test it once with E2-A on the pairs already on disk, and approve one extra snapshot (about 0.4 GB) so there is a
clean holdout. In parallel allow one bounded hunt (one working day, stop rule: zero finds = closed) for *real* cases where a best fit repairs
wrongly; if it finds none, write the thesis as "a working drift explainer + a pre-registered negative result on certified repair", which is honest,
finishable and still journal-shaped as a system/negative-result paper. Do not spend on Option B unless that hunt finds real ambiguous cases.
