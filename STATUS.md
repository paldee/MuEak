# SCHEMA-DRIFT status
## 2026-11-18 opened
Phase 0 started (parallel): (a) evidence check of the landscape's sources and gaps G1-G12 -> `evidence/`; (b) E0 = do standard checks
(Great Expectations / dbt / Soda) pass silently under rename/unit drift? -> `e0/`; (c) mine katgpt-rs + our kb for transferable mechanisms ->
`ideas/KATGPT_AND_KB_TRANSFER.md`; (d) Gemini Hydrogen-high blind ideas -> `ideas/GEMINI_BLIND.md`. Then Fable designs a solution shortlist,
then an independent novelty audit; the owner picks.

## 2026-11-18 evening — Phase 0 done
- Evidence (3bcadb4): 27 claims, 19 VERIFIED-SOURCE / 5 OVERSTATED / 0 CONTRADICTED / 3 UNVERIFIED; G3 narrowed by AegisFlow 2610.06971; G5/G6 open (search-level).
- E0 (6ca8491): typical checks silent on 6/9 drifts (4 corrupt aggregates); careful suite silent on 2/9 (gross->net, swap); sensitive checks false-alarm on real change (H1/H2).
- Fable design (74b8e28): A witness-certified repair (top), C cross-column, B marginal-only (theory), benchmark fallback; F1 on OpenFoodFacts.
- Novelty audit (3f4e9a7): paired transform fit = PRIOR (Affidavit EDBT 2020, Explain-Da-V 2301.13095, TDE). Surviving framing:
  "from explaining to certifying" = safety contract (uniqueness modulo registered queries, refusal with surviving set), mutation envelope,
  measured wrong-repair rate, real-revision benchmark (real revisions as hard-negative nulls + injected positives). Owner to choose.

## 2026-11-18 night: dcert MVP M0 + M1 built (`dcert/`, owner approved name and start)
- Rust workspace (5 crates, ~2400 lines incl. tests), DuckDB bundled (`duckdb =1.20000.2`); first build 16m38s on 2 cores (release), incremental 1-2 min. CPU only, all under `cpucompute.lock`.
- M0: CSV / Parquet / DuckDB-table inputs, verdict JSON + JSON Schema (`dcert/schema/verdict.schema.json`), CLI `dcert check --old --new [--key] [--queries] --out` (exit 0/10/20/2). Self-pair -> all PASS; E0 seed 11 vs 12 `order_id` (reused surrogate) rejected by the key validity test.
- M1: E0 generator re-implemented in Rust with a real overlap window (last 12000 of 60000 reference rows re-delivered + 48000 fresh rows), D0-D9, H1, H2. Engine: closed-form fits (prior-art layer, labelled as such), conflict counter, coverage + uniqueness-modulo-Q clauses, history-calibrated natural-mutation envelope, mixed-regime check v0, exact replay of registered queries on DECIMAL-normalised views, repair view SQL.
- **Acceptance (pre-registered in `dcert/DECISIONS.md` D-02..D-04 before any run): 12 scenarios x 5 seeds x 2 modes (registered report / default Q = all columns) = 120/120 intended decisions, 0 wrong repairs**; every REPAIR reproduces the truth table AND the truth revenue report exactly (DECIMAL equality) on the whole new batch; D9 -> QUARANTINE with "affine x*93/100" diagnosis; H1/H2 -> PASS; D7 -> PASS(flag dropped_not_read) under the report query, QUARANTINE under default Q. Extras 80/80: H1u (uniform +8% on re-delivered rows) QUARANTINE (false quarantine by plan bookkeeping), x^1.1, per-group scale, row-dependent tax, mixed regime all QUARANTINE; 1% natural revisions: no history -> QUARANTINE, with history -> PASS, D2 + revisions with history -> REPAIR. Plus 3 ambiguity tests, 4 M0 tests; `cargo test --release` 29 tests green (~2 min).
- Matrix: `dcert/results/m1_acceptance_matrix.txt`, raw: `dcert/results/m1_acceptance.json`.
- Caveats (no overclaim): synthetic data designed with the drifts in hand; the passing matrix shows the machinery, not field performance. The scenarios were not changed after seeing results; one message-only change is logged (D-05). Witness-dependent: no tier B/C yet, so witness-free feeds are quarantined with "no witness evidence". Algebra gaps listed in DECISIONS D-03. Generator streams differ from the numpy E0 data (D-01).
- M2 needs: real witness-bearing data (OpenFoodFacts pair, NYC TLC for tiers C/B), tiers B and C, hardened mixed-regime check, the naive-explainer baseline and ablations (KILL-5 vacuity test is not run yet), E1 prereg, `dc-bench` injector over real pairs, per-column time/RSS measurements.

## 2026-11-18 late night: E1 prereg reviewed, THRESHOLD-LOCKED (not frozen, nothing downloaded or scored)
- Review `reviews/FABLE_E1_REVIEW_2026-11-18.md`; fixes R-01..R-10 in `dcert/DECISIONS.md` D-07. Main ones: KILL-5 made one-sided (the draft let a better-covering naive explainer escape) with two naive arms;
  D7/D9 target repairs and non-target repairs now kill; KILL-6 like-for-like on the E0 feed; full-width arm (33 columns, seed 1); mechanical KILL-1 adjudication; cumulative cap;
  budget made feasible (draft was ~4.2 h serial vs the 2 h cap: now 4 shard processes, ~60 min expected on synthetic timing).
- Tests: 46 green on synthetic data. Reviewer's prior: STOP via KILL-5 is the most likely single outcome (0.40).
- Next (orchestrator): download + prep -> data sha256 -> `e1_build_prereg.py --data-sha ... --freeze 'FROZEN ...'` -> freeze commit -> owner creates `dcert/results/e1/APPROVED_e1` -> `scripts/run_e1.sh`.

## 2026-11-19: owner chose option A; `PLAN_A_2026-11-19.md` written (plan only, nothing fetched or scored)
- Product `dcert-A`: PASS / REPAIR / REFUSE(named class) + AUDIT findings (changes on rows whose version fields did not move). Certificate dropped.
- Academic claim chosen: (a) undeclared reprocessing measured over releases (primary; needs more OFF revisions + a second source) + (b) identifiability
  / refusal rule (supporting, elementary) + E1 negative result; (c) real wrong-repair rate only if the one-day hunt finds Level-1 cases (zero = closed).
- Holdout c = HF revision `3f4070df95af64bf5e97eaa0c0cece0cbc658f53` (2026-11-18; one day after b; file 4.6% smaller than b, cause unknown).
- OFF has `last_updated_t` and `rev` (not kept by E1 prep): "undeclared" so far means "edit clock unchanged" only.
- Next: Fable review of the plan -> thresholds locked -> code -> fetch c (prep v2) -> freeze -> owner approval -> E2-A. Hunt in parallel (8 h cap).

## 2026-11-19: E2-A and MEAS-A preregs reviewed by Fable, fixed and FROZEN (nothing scored, no approval files)
- Review `reviews/FABLE_E2A_MEASA_REVIEW_2026-11-19.md`: both FREEZE-AFTER-FIXES; fixes in `dcert/DECISIONS.md` D-10. H was not opened; MEAS-A was frozen from manifests only.
- E2-A: cap 4 x 2,550 s = 2.83 CPU-h (owner 3 h rule), estimate 1.75-2.5 CPU-h, wall <= 43 min; plan 1 audit + 5 null + 564 primary + 48 full-width + 48 ablation + 1,125 frontier.
- MEAS-A: cap 3,600 s; scan counters excluded from every line; labels SUPPORTED-RECURRENT / -SPORADIC / WEAK-FORM-ONLY-M2 / KILLED-M1-anecdote / INVALID-PAIR.
- Reviewer priors: E2-A PASS-A 0.37, STOP-A 0.52; MEAS-A anecdote 0.43, weak form only 0.41, supported 0.11.
- Next (owner): create `dcert/results/a/e2a/APPROVED_e2a` and `dcert/results/a/meas/APPROVED_meas_a`; then `scripts/run_e2a.sh`, `scripts/run_meas_a.sh`; adjudication by a non-Claude model before the final score.

## 2026-11-19 (late): option A results written up (`RESULTS_E2A_MEASA_2026-11-19.md`; ledger E361 E1, E362 E2-A, E363 MEAS-A; kb SCHEMA-DRIFT records)
- E2-A **PASS-A**: dcert-A 0 wrong repairs in 1,631 episodes, coverage 260/260 = naive, 0/165 action on untouched cells, 0/48 D9 repaired. **A5 fired**: retained coverage 0.567 (199/351) < 0.80 -> the margin rule is not free safety.
- Frontier (1,014 episodes): wrong / coverage dcert-A 0 / 0.198; naive+guards 15 / 0.352; naive-t01 47 / 0.330; naive 79 / 0.552. Core product evidence; one retrospective pair, injected drifts, random cross-product revisions.
- A6 INCOMPLETE (adjudication by a non-Claude model owed): 10,462 U1 records, all `last_updated_t` moved, U2 = 0, pattern coverage 0.631 (< 0.70).
- MEAS-A **KILLED-M1-anecdote**: 1 of 4 pairs positive (a -> b, the discovery pair); U2 = 0; M3 INCOMPLETE (adjudication owed). Claim (a) dead; "undeclared" only for consumers of `last_modified_t`.
- Owner decision pending: next-step options 1-3 in section 4 of the results doc (product + thesis artefact / focused frontier paper / stop academic track). Not decided.
