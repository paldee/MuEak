# SCHEMA-DRIFT — silent schema/semantic drift in data pipelines (Rust tool dcert)
Human page. Agent docs: `AGENTS.md`, `STATUS.md`. State 2026-11-21; nothing running. Topic chosen by a friend (data engineer); our role is a feasible, different solution, journal-first, Rust.

## Goal
A tool and measurement that catches drift that GE/dbt/Soda style checks pass silently, with named refusals instead of unsafe auto-repair.

## Key results (2026-11-19, CPU Rust, real Open Food Facts revision pairs)
- **E361** E1 certificate repair: STOP (KILL-3 false quarantine 157/165, KILL-5); certificate idea dead as built.
- **E362** E2-A dcert-A (best fit + named refusals + audit): PASS-A, 0 wrong repairs in 1,631 episodes, coverage 260/260 = naive; A5 FIRED (retained coverage 0.567 < 0.80); A6 adjudication by a non-Claude model owed.
- **E363** MEAS-A undeclared reprocessing: KILLED-M1-anecdote (1 of 4 pairs positive). Claim (a) dead.
- Decision pending: next-step options 1-3 in `RESULTS_E2A_MEASA_2026-11-19.md` section 4 (product + thesis artefact / focused frontier paper / stop academic track); the owner chose "path 1: pack dcert-A as a tool + docs for the friend's thesis" on 2026-11-19.

## Papers / PDFs
Thai explainer: `docs/explainer_th/SCHEMA-DRIFT_EXPLAINER_TH.pdf`. Product plan `PRODUCT_PLAN.md`; plan `PLAN_A_2026-11-19.md`.

## Folder map
`dcert/` Rust workspace (crates, scripts: `m1_acceptance.sh`, `run_e1.sh`, `run_e2a.sh`, `run_meas_a.sh`; own README and DECISIONS.md); `prereg_*.json` + `PREREG_*_DRAFT.md` frozen; `inputs/` friend's landscape; `hunt/`, `e0/`, `ideas/`, `evidence/`, `reviews/`, `docs/`.
