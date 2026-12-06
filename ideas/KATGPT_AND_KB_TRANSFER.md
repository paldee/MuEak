# SCHEMA-DRIFT: transferable mechanisms from katgpt-rs and our own KB (2026-11-18)
Scope: find mechanisms that could become components of a drift SOLUTION (identify the old->new transformation, certify it from aggregates,
abstain/quarantine with a risk bound, replay-check downstream). Read first: `../AGENTS.md`, landscape `../inputs/SCHEMA_DRIFT_landscape_2026-11-18.md`
(§1 silent damage, §5 taxonomy, §6 why silent, §10 gaps G1-G12). Nothing here was built or run for this file; every "evidence" tag says what
the SOURCE measured, not what a drift system would do. katgpt numbers are toy/synthetic unless stated. Source tree read: working clone
`/home/user/flyproj/kagpt/katgpt-rs` HEAD 85af2a806 (read-only; no fetch done). Prior catalogue: `../../../ideas_2026-11-18_efficient_arch/katgpt/KATGPT_CONCEPTS.md` (K1-K24).
Evidence tags: (M-toy) measured in katgpt/our toy; (VR) VERIFIED-REPRODUCED in our DATA-ENG evidence ledger; (S) design idea only.

## 0. The frame these transfers plug into (one paragraph, so the rows below are comparable)
Drift component map: **C1 hypothesis class** (a small algebra of transforms: identity, scale x c with c in {10^k, 1/10^k, 1/100...}, offset +b
(BE->CE 543, tz hours), affine, column swap, bijective code remap, null-sentinel map, composition of two); **C2 fit** (choose the transform that
explains old-window vs new-window); **C3 certificate** (a computable statement "this transform explains the new data on all checked aggregates
within tolerance tau", with an explicit failure signal); **C4 decision** (auto-fix / quarantine, with a bound on wrong-auto-fix rate = G3/G5);
**C5 replay** (re-run downstream aggregates under old vs repaired mapping; compare exactly); **C6 evaluation** (labelled drift benchmark,
hard negatives = real value shifts, G2/G6/G12); **C7 ledger** (what was decided, on what evidence, replayable).

## 1. Candidate transfers

### T1. Closed-form fit + conflict counter as the certificate (C2+C3)  [A1 HF-TMM]
- **Source.** KB claim `C-EFF-ARCH-a1-hftmm-exact-toy-identification`; code `ideas_2026-11-18_efficient_arch/katgpt/a1/hftmm.py` (line 111: model is
  `accepted` only if all required cells observed AND conflicts == 0); results `.../katgpt/A1_RESULTS.md` (gate pre-registered before the run, commit 5b1210c).
- **Mechanism.** No gradient: fit by linear algebra from raw observations, and count the observations the fitted object contradicts. Accept iff
  the counter is 0 AND every required cell was observed; an incomplete fit is refused, not guessed.
- **Measured (M-toy).** 118 complete fits: the 92 with c = 0 were all exact, the 26 with c > 0 (min 11 conflicts) were all wrong, 2 incomplete
  fits refused; 0 accepted-wrong (gate P2/K1). Toy: bundle-rational S3 automaton, weak SGD baselines (the result file says so itself).
- **Maps onto drift.** For rows that can be paired (join key present, or old and new columns coexist during a migration window) fit each transform
  in the C1 algebra in closed form (scale: ratio of two aggregates; offset: difference of means / medians; recode: contingency table old code ->
  new code; swap: permutation test) and define conflicts = number of paired rows the fit does not reproduce (recode: old code mapped to >= 2 new
  codes; non-injective map; affine: residuals beyond tau). Required cells = every distinct old code / value-range seen in the old window; unseen
  new code => "incomplete" => refuse. This turns C3 into "conflicts == 0 AND coverage complete", which is a test, not a score.
- **Guarantee.** Deterministic, not statistical: on the observed rows an accepted transform reproduces ALL of them; for recodes, c = 0 means the
  map is a function (and injective if checked). It says nothing about unseen future values (hence the coverage clause) or about rows that are not paired.
- **Covers.** Unit/scale, calendar offset, tz offset, bijective code remap, swap, null sentinel (map {NULL}->{-1} is a recode), rename (if paired by
  key or value-sketch). Not: definition change (`revenue` gross->net), many-to-one recodes (merged categories), unpaired shifted distributions.
- **Honest risk.** This is a functional-dependency / consistency check plus ratio estimation; the Hankel-SVD/spectral part of A1 is irrelevant
  here and spectral learning is 2009-2017 prior art (audit: PARTIALLY-PRIOR). What transfers is the DISCIPLINE (exact-or-refuse, counter, coverage
  clause, pre-registered "accepted-wrong = kill" line), not novel math. Novelty must come from the algebra + aggregate-only certification (T4/T8).

### T2. Finite-sample risk-controlled abstention calibrator (C4, G5)  [risk_control_exit.rs]
- **Source.** `crates/katgpt-core/src/risk_control_exit.rs`: header lines 1-60 (Plan 575; Conformal Thinking arXiv:2602.03814), `ucb_half_width` l.347,
  `calibrate_into` l.637, `fell_back` l.590/636, `PiGePcMonitor` l.750.
- **Mechanism.** Choose thresholds on a labelled validation set so that `Risk_hat + sqrt(ln(1/delta)/(2n)) <= epsilon` (Hoeffding UCB), with a
  monotonicity check that REFUSES the span where risk is not monotone in the threshold, a conservative fallback flagged `fell_back` when no grid point is feasible
  (never silently certifies), and a distribution-shift tripwire (`PiGePcMonitor`) that disarms the lower threshold when it filters more correct than incorrect items.
- **Maps onto drift.** Score = T1 certificate margin (or tau-normalised residual). Decision: accept auto-fix iff score >= lambda; else quarantine.
  Loss = "auto-fix applied AND wrong" (bounded [0,1]). Calibrate lambda on injected-drift episodes with known truth so that risk of a wrong
  auto-fix is <= epsilon with confidence 1-delta. `fell_back` = quarantine everything. The tripwire = detect that real drift no longer looks like the calibration drift (G12).
- **Guarantee.** P(wrong auto-fix risk > epsilon) <= delta, ASSUMING calibration episodes are exchangeable with deployment episodes. Our own scale
  check: with 0 errors in n trials the one-sided 95% bound is 1-0.05^(1/n); our DATA-ENG prereg got 13.9% from n = 20 (PREREG_S1E1 line 218, verified source), so
  epsilon = 1% needs n >= ~299 zero-error episodes; the Hoeffding form is looser (n >= ln(1/delta)/(2 eps^2) for a zero-risk point is larger still), so use exact
  binomial/Clopper-Pearson for the accept zone and keep Hoeffding only as the fallback.
- **Covers.** All types, because it sits after the certificate; it is what addresses G3/G5.
- **Honest risk (high).** This is conformal risk control / Learn-then-Test (Angelopoulos, Bates et al.); the landscape itself warns reviewers will say
  "known technique applied" (G5 note). The exchangeability assumption is exactly the weakness of injected-drift evaluation (G12). katgpt's numbers are
  for compute-exit on reasoning loops (M-toy at best); nothing there transfers as a result, only the interface (refuse non-monotone span, `fell_back`, tripwire).

### T3. Three-zone decision with confidence intervals instead of point thresholds (C4 / C6)  [our s1e1_verdict]
- **Source.** `lines/DATA-ENG/scripts/s1e1_verdict.py` l.22 (paired-ratio median + percentile bootstrap CI, B = 2000, fixed seed) and l.256-258
  `band(ci)`: BELOW if CI.hi < lo, ABOVE if CI.lo > hi, else IN-BAND; frozen in `PREREG_S1E1_2026-11-17.md` + `prereg_s1e1.json`. KB rule
  `L-CROSS-never-change-frozen-thresholds-after-data`.
- **Mechanism.** A decision is made only when the whole CI sits on one side of a pre-written band; the middle zone is its own verdict ("IN-BAND/undecided"), not coin-flipped.
- **Maps onto drift.** Per-column evidence (e.g. ratio new_sum/old_sum, or fraction of rows equal under the transform) with a bootstrap CI over row-groups/partitions:
  accept-transform / reject-transform / **quarantine = CI straddles tau**. Three outcomes match the loud/silent asymmetry of landscape §6 item 5 (wrong fix is worst, so the middle zone defaults to quarantine).
- **Guarantee.** Only that the decision is invariant to the pre-registered rule; coverage of a percentile bootstrap is approximate (our own prereg notes it is coarse for n = 11-15).
- **Covers.** All drift types with an aggregate statistic; useful for the unpaired case where T1 cannot count conflicts.
- **Honest risk.** Standard hypothesis-test banding; value is process (frozen thresholds, null floor measured first, `L-CROSS-validate-instrument-before-experiment`), not novelty.
  Bootstrap over autocorrelated partitions (time) is wrong unless blocked; must be handled.

### T4. Search over a composed transform vocabulary with a selection/calibration split (C1+C2)  [bet_search / ruliology]
- **Source.** `crates/katgpt-extract/src/bet_search/` (authored bet vocabulary + exhaustive search over compositions on a SELECTION split, split-conformal interval on a
  disjoint CALIBRATION split; `estimate.rs` l.34-44: "a coverage number produced on merged comps is NOT a ..."); `crates/katgpt-ruliology/src/fsm.rs` (exhaustive enumeration of all
  small programs, Pareto filter). KB lesson `L-CROSS-controls-mirror-headline-estimator` (null bias of a max-selected statistic must be computed before freezing a bar).
- **Mechanism.** Enumerate all compositions up to depth d from a small authored vocabulary, pick the best on one split, certify on the other. The selection step is part of the estimator,
  so the null floor must be measured for the MAX over candidates.
- **Maps onto drift.** Hypothesis class C1 has |V|^d members (about 10^2-10^4 with scales x offsets x swaps x remaps at d <= 2). Pick the best-fitting member on the first half of the
  new window, certify (T1 conflicts, T2/T3) on the second half; report the family-wise null: how often does some wrong member reach conflicts = 0 on pure no-drift data (hard negatives, G6)?
- **Guarantee.** Selection-bias-free coverage by data splitting; false-fit rate across the whole family measured on null data (a Bonferroni-style bound is available since |family| is known).
- **Covers.** Nested drift (rename + unit simultaneously, the "very hard" row of §5) is the point: composition of two transforms is just depth 2.
- **Honest risk.** Program synthesis by enumeration is textbook; ambiguity is real (scale x1000 vs a genuinely changed variable can be observationally equal on an aggregate; two
  members can tie). The system must output the TIE as abstention, not pick one. katgpt evidence here is design plus unit-level gates (S / M-toy).

### T5. Replay check with reproducible aggregates (C5)  [DATA-ENG S1E1, VERIFIED-REPRODUCED]
- **Source.** `lines/DATA-ENG/RESULTS_S1E1_2026-11-18.md` §1-3 (frozen verdict; C1_VALID: BIN/FAST/EXACT sums reproducible in every kernel cell, FAST = EXACT 0 ulp, BIN within its
  bound); `evidence/EVIDENCE_LEDGER.md`; KB `L-DATA-ENG-reproducible-sum-comparator`, `N-DATA-ENG-s1e1-reproducible-sum-beats-incumbent` (KILLED on cost).
- **Mechanism.** Float SUM/AVG depend on row order, thread count, partitioning: 12 permutations of 2M ill-conditioned doubles give 12 / 10 / 10 distinct bit patterns in DuckDB 2.0.0 /
  Polars 2.1.0 / DataFusion 55.0.0 (integer control: 1); harm in 4 engines is cent-level row flips (tie keys, HAVING/top-k). A binned or exact accumulator makes the sum a function of the multiset.
- **Maps onto drift.** The replay check compares downstream aggregates (a) under the old mapping, (b) under the repaired mapping, and (c) the repaired-vs-old reconciliation sum_new = c * sum_old.
  If (c) is evaluated in native floats the equality test itself has order-dependent ulp noise, which either forces a loose tau (misses small drift) or produces false alarms. Evaluate the
  certificate's aggregates with an exact/binned sum on the CERTIFICATION SAMPLE only. Error bound: BIN's stated bound becomes tau's floor.
- **Guarantee.** Replay equality that is bit-exact and independent of execution plan, so a mismatch is attributable to data/mapping, not scheduling.
- **Covers.** All numeric drift; critical for scale (x1000) and offset checks where the reconciliation is an equality.
- **Honest risk.** Our own K3 line says this implementation is NOT cheaper than the incumbent (Mueller et al. ICDE 2018, 1.9-2.4x); so do not claim a faster operator, claim the use.
  Timing numbers in RESULTS are labelled indicative (load contamination). Integer/DECIMAL columns need none of this (nuisance control: 0 silent). Not a drift-specific idea.

### T6. Parquet footer statistics as zero-scan aggregates for certification (C3)  [DATA-ENG NaN/-0 matrix]
- **Source.** KB claim `C-DATA-ENG-s1e1-parquet-nan-signed-zero-pruning-matrix` (supported): 5 writers x 13 predicates x f32/f64 x 6 NaN/zero cases; mismatches vs in-memory oracle:
  DataFusion 97/1,560, DuckDB 108/1,560, Spark 108/1,560, pyarrow.dataset 12, Polars 0; most classes already reported upstream (`not_allowed`: we found new bugs). Parquet total order + nan_count (PARQUET-2249).
- **Mechanism / mapping.** min/max/null_count/nan_count per row group are free aggregates: scale c shows as min' = c*min, max' = c*max (order flips for c < 0); offset as +b on both; sentinel null as
  null_count falling to 0 with min jumping to -1. A drift monitor reading footers detects and partly certifies without a scan.
- **Guarantee.** None by itself; it is a necessary-condition filter (stats consistent with transform T). The matrix is the warning: engines that prune on stats drop matching rows on NaN / signed zero
  / mixed old-new statistics, so the certificate must read stats with total-order semantics and use nan_count, or fall back to a scan.
- **Covers.** Scale, offset, null-representation changes on numeric columns; not categorical recodes beyond min/max.
- **Honest risk.** Necessary-not-sufficient; min/max are extremely weak (any shift with the same extremes passes). Also relevant as a drift TYPE: NaN-to-NULL conversion by tools
  (`L-DATA-ENG-spark-pandas-nan-becomes-null`, exploratory) is a real silent semantic change at ingest.

### T7. Cross-engine / transpiler divergence as a ground-truthed semantic-drift benchmark and an execution oracle (C6, G2)  [DATA-ENG D1]
- **Source.** `lines/DATA-ENG/SHORTLIST_DWH.md` D1; `evidence/EVIDENCE_LEDGER.md` D1-5..D1-12, D1-17: sqlglot #8531 (Trino->DuckDB integer division (4,-4,-4) vs (3,-3,-3)), #8853
  (`CAST(2.5 AS INTEGER)` 3 vs 2 DuckDB vs SQLite, unfixed in 30.32.0), #7152 (`LEAST(a,b)` -> `a` on SQLite): all three VERIFIED-REPRODUCED on pinned sqlglot.
- **Mechanism.** Same query, two engines, different results = a semantic drift with an oracle (the source engine's answer). Axes catalogued by Gemini lead: division typing, rounding mode,
  NULL ordering, date/timezone truncation, empty-set/NaN, collation.
- **Maps onto drift.** (i) G2: a public benchmark of semantic drift (units, rounding, null ordering, tz truncation) with exact labels, generated by running real engines, not hand-injected
  (partial answer to G12 "injected vs real"). (ii) Replay oracle: a repaired pipeline is executed on both mappings in DuckDB/DataFusion and compared (T5).
- **Guarantee.** Labels exact by construction (oracle = reference engine); no claim about incidence in production (G1 stays open).
- **Covers.** Rounding/typing/null/tz semantics; not column renames or unit changes.
- **Honest risk.** Mainly DATA-ENG D1's territory; three of five cited sqlglot issues were closed `not_planned` (OVERSTATED triage claim), so do not rely on upstream acceptance. Engine divergence
  is a different mechanism from source-system drift; reviewers may say it is a differential-testing paper (PolySQL arXiv 2605.07796 adjacent).

### T8. Group structure / invariant-subspace view of the transform algebra: identifiability from aggregates (C1, theory)  [K19]
- **Source.** `crates/katgpt-core/src/group_invariance_probe.rs` (commutant basis in closed form, 10 unit tests, no benchmark) and `.research/444`, `.research/408` (TILR invariant-subspace gate); catalogue K19.
- **Mechanism.** A symmetry group acts on the data; objects (weights, here statistics) that commute with the group are invariant; the commutant is computable in closed form.
- **Maps onto drift.** The transform algebra is a small group/semigroup (scale: multiplicative group, offset: translation group, affine = their semidirect product, recode/swap = permutation
  group S_k, compositions closed). Question: which aggregate vectors a(x) (mean, var, min, max, quantiles, histogram of ranks, cardinality, null count) are INVARIANT under which subgroup and
  EQUIVARIANT in a known way under the rest? The map g -> a(g.x) is injective on a family of distributions iff g is identifiable from the aggregates. This yields a theorem of the form
  "transform g in G is identifiable from aggregate set A on distribution class D; if D is scale-free (e.g. Pareto) scale is NOT identifiable from the marginal, so abstain".
- **Guarantee.** A formal identifiability / impossibility statement (what no aggregate-only certifier can do), which is the missing "prove it" half for G4 and justifies abstention honestly.
- **Covers.** Defines the boundary: affine and permutation drifts identifiable from moments/ranks under mild conditions; definition changes and many-to-one maps not.
- **Honest risk.** Moment-matching identifiability and invariant theory are classical; katgpt contributes only the vocabulary (the code is for neural weights, not data). Value is a clean theorem
  in a new setting, not a new technique. Needs actual proof work; nothing in the repo proves it.

### T9. Replayable repair certificate with hash chain and claim-strength ladder (C7)  [proof-cert, claim_rubric, kb number provenance]
- **Source.** `crates/katgpt-proof-cert/src/{certificate.rs,chain.rs,serde_impls.rs}` (`ProofCertificate` with `prerequisites`, `implies`, BLAKE3-checked file I/O, `verify_proof_chain` topological
  verifier); `crates/katgpt-claim/src/claim_rubric/` (L1 behavioural / L2 functional / L3 causal evidence ladder, flags overclaiming vocabulary); our `kb/SCHEMA.md` §4 number-provenance
  rule (every number carries a source path + key, checked by `kb validate`) and `prereg` fields (threshold_lock_commit, freeze_commit, sha256).
- **Mechanism / mapping.** Every automatic repair emits a record: transform, evidence (aggregate digests, conflicts, CI), threshold-lock id, calibration set hash, upstream repairs it depends on
  (a chain: "repair B assumes repair A"); the chain is re-verified when A is revoked. The ladder labels the claim: L1 "values are consistent with T", L2 "downstream aggregates reproduce under T" , L3 "T
  is the producer's intended semantics" (never claimable from data; this is the `revenue` definition-change case, §5 last row).
- **Guarantee.** Auditability and tamper evidence (integrity), not correctness. Dependency revocation closes G8 partially (versioned baselines).
- **Honest risk.** Bookkeeping; data lineage and data contracts exist (G10/G11). Good engineering and a clean way to state what is NOT certified; low research novelty. The proof-cert examples in katgpt are games/latency properties (M-toy).

### T10. Output contract: abstain with a guess, never a silent value  [temper.rs]
- **Source.** `crates/katgpt-extract/src/temper.rs` (`gate_located` l.285, `assemble_answer` l.332; header l.1-45): fused abstain = calibrated confidence AND corpus distance, per-field-kind residual
  pools refit from realised outcomes, "null-with-guess" emission enforced by construction (a guess never coexists with a value). Same crate: typed date/number parsers (Duckling/Recognizers-derived).
- **Maps onto drift.** Per-column pipeline output type = {repaired value, quarantined-with-suggested-repair, untouched}; the suggested repair is exposed but never applied. Typed parsers give cheap
  candidate calendar/number-format hypotheses (e.g. year >= 2400 => BE). Residual pools refit from outcomes = recalibration of tau per column.
- **Guarantee.** Interface-level: invalid combinations unrepresentable. No statistical claim.
- **Honest risk.** Design pattern (selective prediction / reject option); parsers are format checks that Great Expectations-style regex already cover; katgpt gates are mechanism checks, not quality (M-toy).

### T11. Hash cliff vs graded decay when matching columns by value sketches (C2 for rename)  [K12/K13]
- **Source.** `.docs/03_memory/lattice_memory.md` (law l.30-44): exact n-gram hash recall 0.379 -> 0.004 under a tiny key perturbation vs E2LSH lattice 0.983 -> 0.157 over 0.1R-2R; `.research/278` (Engram).
- **Maps onto drift.** Detecting rename or swap by comparing column value sketches: an exact digest (S4 multiset hash) matches only identical content, so it identifies unchanged columns and fails
  on any scale/offset; an LSH/quantile sketch degrades gracefully. Use exact digests to certify "unchanged" (a rename with equal digest is an exact rename) and graded sketches only to PROPOSE candidates.
- **Honest risk.** Standard schema-matching practice (instance-based matching, MinHash); gain is only the exact-vs-graded split. Numbers are M-toy synthetic.

## 2. Mechanisms read and rejected (so they are not re-read)
K1 token-value table (analogy to code-indexed dictionary tables; no drift role beyond ordinary profile stats; its P3 reconstruct step FAILED 14-15x), K2 HOLA, K3/K4 loop convergence deciders (QRR, InfiLoop),
K5 RLS depth memory, K7 Percepta compiled-weights VM (output-equality verification still BLOCKED in the repo), K9 TPR, K10 PKM/Hebbian, K11 attention matching, K14, K16-K18, K20 (closed-form head fails on deployed
shapes: a caution for T1: test on deployed shapes, not tuned ones), K22-K24, `set_admission.rs` (greedy diversity admission; only "semantic-drift" in its name). Compiled spec->DFA validator (K8, `katgpt-validator`,
Plan 259) could compile a data contract into a fast format checker, but that is a regex/schema validator renamed: skip. K15 caution is real though: "relative-residual halt is a growing-denominator trap"
(note 529 l.42; same lesson as KB `L-DEQ-CAPTURE-no-relative-residual-fixed-point`): relative tolerances on growing aggregates (cumulative sums) hide drift, so use absolute/ulp-bounded tolerances in T5.
Not found in KB despite search: "SCD2" (only in DATA-ENG shortlists: order-independent SCD2 is "one paragraph, not a contribution"; the landscape's G8, versioned baselines per schema version, could reuse
validity-interval rows but gains nothing new), "conformal"/"risk-controlled" as KB entries (they exist only as the katgpt module and the landscape's G5 note), "three-zone" by that name (the band() function above is the nearest).

## 3. What combines into one coherent solution (sketch, not a plan)
Drift event -> C1/C4 enumerate composed transforms (T4) -> fit each in closed form on a selection split (T1) -> certify on a held-out split with conflicts == 0 + coverage (T1) and replay aggregate
equality using exact sums (T5) -> three-zone decision with CIs (T3) whose accept zone is calibrated for wrong-auto-fix risk <= epsilon (T2) -> quarantine-with-guess output (T10) + certificate record (T9).
Theory box: identifiability limits (T8) decide when abstention is the ONLY correct answer. Evaluation: injected drift + engine-divergence corpus (T7) + hard-negative real value shifts (G6), with the
pre-registered "accepted-wrong = kill" line (A1 gate style). Everything above runs on public data on CPU in Rust (arrow-rs/DataFusion), per AGENTS.md.

## 4. Ranking (value = usefulness x defensibility; novelty discounted honestly)
| rank | transfer | why it ranks here | main risk |
|---|---|---|---|
| 1 | T1 + T4: conflict-certified closed-form transform fit over a composed-transform vocabulary, with selection/calibration split | the only candidate that gives a deterministic accept test ("conflicts == 0 and coverage complete, else refuse") plus a measured accepted-wrong rate target; A1 shows the pre-registered form (92/92 exact when c = 0, M-toy) | FD check renamed; novelty must come from the algebra and aggregate-only variant; ties/unpaired data |
| 2 | T2 (+ T3 band): risk-controlled abstention with refusal of non-monotone span, `fell_back`, shift tripwire | directly attacks G3/G5, the tightest gaps; code already shows the exact interface; our n-vs-epsilon arithmetic (n >= ~299 for 1%) sets the evaluation size | conformal risk control prior art; exchangeability with injected drift |
| 3 | T5: replay check with exact/binned aggregates | our own VERIFIED-REPRODUCED measurements (10-12 bit patterns per aggregate, cent-level row flips in 4 engines); removes false alarms from float non-associativity | not novel (2018); cost KILLED vs incumbent, so claim use not speed |
| 4 | T8: identifiability theory over the transform group | gives the "prove it" half and a principled abstain boundary (G4); cheap to try on paper | classical moment/invariant results; needs real proofs |
| 5 | T7: engine-divergence corpus + execution oracle | answers G2/G12 with exact labels from real engines, partly already reproduced | different mechanism from source drift; overlaps DATA-ENG D1 |
Below the cut: T9 (audit chain; engineering), T6 (necessary-condition filter; NaN/-0 warning is the useful part), T10 (interface pattern), T11 (exact vs graded sketches), T3 is folded into rank 2.

## 5. Caveats for whoever picks this up
- No katgpt number here is evidence for drift handling; all are toy/synthetic or from other tasks. The only drift-adjacent measured facts are our DATA-ENG ones (T5-T7), which concern float
  aggregation, stats pruning and transpilers, not drift frequency.
- Prior art not re-searched for this file: conformal risk control (LTT), schema matching with instance values, spectral automaton learning. Before any novelty claim run the line's standard
  search-level process (queries listed, labelled "not found", never "does not exist"; L-CROSS-search-upstream-trackers-before-novelty).
- Any experiment from this list needs protocol/prereg first, positive and nuisance controls (L-CROSS-validate-instrument-before-experiment), and the CPU lock rules in `../AGENTS.md`.
