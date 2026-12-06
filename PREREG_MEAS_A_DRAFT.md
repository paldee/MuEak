# PREREG MEAS-A (claim (a): undeclared upstream reprocessing in versioned open data) (written 2026-11-19, before any measurement)

Status: **the status of record is `prereg_meas_a.json` -> `status`** (DRAFT -> THRESHOLD-LOCKED after the Fable review of 2026-11-19 -> FROZEN; the file name keeps "DRAFT", its sha256 is
recorded at the freeze as `doc_sha256`). Review: `reviews/FABLE_E2A_MEASA_REVIEW_2026-11-19.md` (must-fixes G1-G8 applied here and in the code; section 10). No approval file, nothing measured on
the real pairs (synthetic unit tests only). **The review and the freeze read manifests only (row counts, non-NULL counts, column lists, sha256); no data file was opened.** Machine-readable twin:
`prereg_meas_a.json` (rebuilt by `dcert/scripts/a_build_prereg.py meas`). Runner: `dcert-meas` via `dcert/scripts/run_meas_a.sh`. Plan of record: `PLAN_A_2026-11-19.md` section 2, candidate (a).
Hard exclusion: **no pair involves the E2-A holdout H**; the runner does not name H's file (test `the_runner_never_names_the_holdout`).

## 1. Claim and what is measured
Claim (a): *in versioned public data with stable keys, a measurable share of cells change between releases on records whose declared version fields did not change; the changes fall into a few
mechanical patterns; a detector finds and labels them.* Source 1: OpenFoodFacts (OFF). A second source is a later extension (section 8).

Definitions, fixed now (`dc-engine/src/audit.rs`): a **cell change** = the value of a data column differs for the same key (NULL-aware). **E** (declared edit) = the record's edit clock `last_modified_t` differs.
**U1** = cell change on a record whose edit clock did not move. **U1r** = U1 and `rev` did not move. **U2** = cell change on a record where none of `last_modified_t`, `rev`, `last_updated_t` moved. U2 is the strong
("truly silent") form; U1 only says the *edit clock* is blind. Metadata (`last_modified_t`, `rev`, `last_updated_t`, `last_modified_by`, `_bucket`, `_grp`, `code`) is never audited as data.
"Did not move" is `IS NOT DISTINCT FROM` (NULL = NULL counts as not moved; `rev` is non-NULL on every row and `last_updated_t` is NULL on 19-21 rows per file, by the manifests). A pair is **valid**
only if both `rev` and `last_updated_t` exist in both files and it has >= 100,000 unedited joined records; otherwise the claim label is INVALID-PAIR.
**Usage-statistics fields (review G1, fixed before any measurement): `scans_n` and `unique_scans_n` are reported per field but excluded from U1 / U1r / U2 totals, from positivity, from M2, N1 and from the
sample.** Reason, known before this prereg: they are scan counters refreshed by a batch job (post-mortem 1.2: 11.6% of witnesses on a -> b; the manifests show their non-NULL count jump from 243,205 in a
to 283,049 in b), they are not expected to follow the edit clock by anyone, and with them every pair that contains a refresh would be "positive" whatever happens to the data. All other 31 fields count,
including server-computed ones (`nutriscore_*`, `nova_group`, `environmental_score_grade`, `ingredients_n`, `additives_n`): a recomputation of those on unedited records is exactly the phenomenon; the
per-field table shows which fields carry it. Each U1 cell gets one
**kind**: `precision_change` (the longer representation rounded to the shorter one's decimals is the shorter value), `constant_factor` (x10^k), `recount` (integer to integer), `null_backfill`, `null_out`, `recode`
(text label to text label; `nova_group` counts as a category), `other`.

## 2. Pairs (consecutive revisions; unit of replication = pair)
| pair | old -> new | gap | note |
|---|---|---|---|
| m2 -> m1 | 1c2d438c (2026-06-25) -> eac88dec (2026-07-26) | 31 d | unseen by any analysis; the only pair with no prior look |
| h0 -> a | 3dc10b54 (09-23) -> d8315cc6 (10-21) | 28 d | **seen** (E1; post-mortem: ~0 undeclared on four columns) |
| a -> b | d8315cc6 -> 09cc7403 (11-17) | 27 d | **the discovery pair** (post-mortem 1.3); cannot count as confirmation |
| b -> c | 09cc7403 -> 3f4070df (11-18) | 1 d | c has 2.5% fewer rows and a 4.6% smaller file than b (declared metadata knowledge, PLAN_A section 0) |
**What is already known (so the lines cannot be read as blind on four pairs):** a -> b is positive by discovery; h0 -> a showed 0-9 undeclared changes per column on six columns of two buckets (about
0.006% of unedited records), i.e. it is expected negative unless one of the 25 unchecked fields carries a change. So "recurrent" (>= 3 of 4) needs BOTH unseen pairs positive or one of them plus
an unexpected h0 -> a; "anecdote" (<= 1) needs both unseen pairs negative. The two unseen pairs decide.
Prospective power is thin: of four pairs only m2 -> m1 is unseen and b -> c is one day. **Four pairs are not a prevalence estimate**; the claim is "how often it occurs across consecutive revisions of one source", a case series.
Excluded: every pair involving H (m1 -> H, H -> h0 is the E2-A test pair), H -> anything.

## 3. Measurement (per pair, per field, per kind)
Whole prepared files (all ten hash buckets, one row per code). For each pair: joined records, edited records (E), unedited records; U1 / U1r / U2 records (>= 1 changed cell) and cells; for every data field: changed cells,
changed on edited records, U1, U1r, U2 cells, U1 by kind, **U1 share = U1 cells of the field / unedited records** with Clopper-Pearson two-sided 95% CI; record-level U1 share with CI; share of U1 records where `last_updated_t`
moved. Cells within a record are dependent (the CI treats cells of a field as independent binomial trials over records, which is exact for a field, optimistic across fields; the table reports fields separately). No pooling of pairs
into one rate; the pooled counts are descriptive.

## 4. Detector and independent adjudication (fixed now)
The detector is the kind labeller of section 1 (the U1 / U2 classification itself is a mechanical comparison of columns and is checked by the recheck script and the unit tests, not by an adjudicator).
- **Sample.** Per kind, the **50 cells with the smallest seeded hash** pooled over the four pairs (all of them if fewer; hash = FNV-1a of `meas|pair|key|column`), i.e. at most 7 x 50 = 350 cells. Written by `dcert-meas score` to
  `results/a/meas/blind_sample_meas_a.json` with only `id`, `column`, `column_type`, `old`, `new` per cell plus the taxonomy; the key file `sample_key_meas_a.json` (kind and pair per id) is not shown to the adjudicator.
- **Adjudicator.** An agent of another model family than the detector's author (not Claude: Gemini through `agy`, or an OpenCode model), given the blind file and nothing else (no pair, no clock, no detector output, no column
  documentation beyond the type), writes `adjudication_meas_a.json` = `{"labels": {"cNNNN": "<kind>"}}`. Missing labels = INCOMPLETE.
- **Written rule and order of events (review G3).** The rule the adjudicator applies is the taxonomy with its order of application, shipped inside the blind file (`dc-engine/src/audit.rs::TAXONOMY`, `TAXONOMY_ORDER`;
  integer category columns are shown as type `IntCategory`, otherwise `nova_group` 3 -> 4 would read as a recount by definition). The blind sample and its key are written once, by the runner, when the fourth pair is
  done; `dcert-meas score` never overwrites them and refuses to write them if an adjudication file already exists. The orchestrator hands over the blind file only.
- **Rule.** Agreement = exact match with the detector's kind. **M3 supported** iff overall agreement >= **0.80** and no kind that holds >= 10% of all U1 cells and has >= 25 sampled cells has agreement < **0.70**.
  Otherwise M3 KILLED (the claim's "a detector labels them" is dropped; the counts survive). What the adjudication cannot say: whether a change is *reprocessing* rather than a late human edit; it checks that labels follow the
  stated definitions from values alone.

## 5. Kill and narrowing lines (locked now; each is computed by `meas::score`)
- **M1 anecdote.** A pair is **positive** when it is valid and some field other than the two usage-statistics fields has a U1 share with CP lower bound >= **0.001** (0.1% of unedited records; PLAN_A: "< 0.1% of unedited rows per column" is the level of h0 -> a, which the post-mortem measured as 0-9 of 147,433
  records per column, i.e. 0.000-0.006%). Claim (a) in its "frequent" form needs **>= 3 of 4 positive pairs**; **<= 1 positive pair = anecdote (kill M1)**, 2 = "sporadic" (reported, not killed). The justification: a -> b alone is the discovery
  pair and cannot confirm itself; a rate above the h0 -> a level in a second, third pair is the minimum that makes "frequent" more than one event.
  **Why 0.001, fixed before data:** it lies between the only two levels known when PLAN_A was written, about 0.00006 (h0 -> a) and 0.003-0.010 (a -> b), near their geometric mean (0.0004-0.0008): a factor 17 above the
  h0 -> a level and a factor 3-10 below the a -> b fields, so it separates "the background of late edits and export noise" from "an event of the a -> b kind". It is one field in one pair, not a rate per day: the gap (1 to 31 days) is not normalised
  because the hypothesis is batch events, not a continuous rate. **Answer to question 1:** the CP bound alone is kept; with >= 100,000 unedited records (validity) it already implies >= 120 U1 cells of that field,
  and on the real files (about 700,000 unedited records) more than 700. An absolute count would add nothing; the validity floor is what stops a tiny or broken join from qualifying.
  **Wording limit:** three or four positive pairs are labelled "recurrent on consecutive OFF revisions (k of 4)". The words "frequent", "common" or any prevalence are not licensed by four pairs of one source.
- **M2 declared by other version fields (this is the line that says "the changes were declared" and kills the strong form of claim (a)).** Pooled over the positive pairs, the strong form needs **U2 cells >= 200 and
  U2 / U1 >= 0.20 and >= 200 U2 cells in at least one positive pair other than a -> b** (review G2: the discovery pair cannot carry the strong form alone); otherwise the strong form is dropped and the claim shrinks to
  "consumers who track only the edit clock are blind" (PLAN_A: "U2 near zero while U1 is high: OFF did declare it in `last_updated_t`").
  **Why these numbers, fixed before data:** 200 cells is A6's minimum and allows 50 sampled cells for four kinds; 0.20 means that a consumer who tracks all three version fields still misses at least one changed cell in
  five. Below that the three fields together declare more than 80% of the changes and "undeclared" is the wrong word. Both are conventions stated in advance, not derived.
  **Reading rules, fixed now:** (i) U1r = U1 means `rev` never moved with these changes (they are not stored edits); (ii) U2 << U1 with `last_updated_t` moved on the U1 records means OFF declared the reprocessing
  in its processing clock; (iii) the base rate is reported next to it: if `last_updated_t` moved on nearly ALL unedited records (changed or not), the field marks "the product was touched by a batch job", it does not
  say which values changed, and the report must say that the declaration exists but does not localise the change. No threshold is attached to (iii).
  **Other facts that would kill or reword claim (a) whatever the counts:** OFF documentation stating that `last_modified_t` covers contributor edits only and that derived fields are recomputed without it (then the
  honest wording is "documented, but invisible to consumers of the edit clock"); a prior measurement found by the novelty search.
- **M3 detector** (section 4).
- **N1 narrowing (not a kill).** If NULL back-fill + NULL-out are >= 90% of all U1 cells the claim narrows to "completeness fill", not value reprocessing.
- **Claim label** (pure function of the records): INCOMPLETE (a pair missing) / INVALID-PAIR / KILLED-M1-anecdote / WEAK-FORM-ONLY-M2 / KILLED-M3-detector / INCOMPLETE-ADJUDICATION / SUPPORTED-RECURRENT (>= 3 positive
  pairs) / SUPPORTED-SPORADIC (2 positive pairs). Order of evaluation M1, M2, M3. `frequency` (recurrent / sporadic / anecdote) is reported with every label.
- **Known measurement threats (declared, not testable from the derived files):** the prep keeps one row per `code` (latest `last_modified_t`; a tie is broken arbitrarily) and the first entry of a nutrient in the
  `nutriments` list; duplicate codes or duplicate nutrient entries whose order differs between dumps would appear as U1 cells. Raw files were not kept, so their frequency is unknown; the per-field, per-kind table
  and the examples (5 per kind and field) are what a reader can inspect. Nutrient values are rounded to 4 decimals by the prep, so `precision_change` is judged on rounded values.
- **Not tested here, so not claimed:** that the changes are upstream *reprocessing* (no changelog is read; a documentation snapshot of what `last_modified_t`, `rev`, `last_updated_t` promise is a precondition of any wording and is the
  next step after this run), that anything generalises beyond OFF (section 8), novelty (a search is still required before any wording; search-level only).

## 6. Budget and gates
Single process, four pairs in order, `nice -n 15 flock cpucompute.lock`, cargo `-j 2`, DuckDB 2 threads, cap 3,600 s cumulative; after the first pair the runner projects 4x its time and exits 6 if over the cap. Drafter's estimate: 1-3 min
per pair (SQL over ~750k joined rows x 33 columns plus fetching the U1 cells), well inside the cap; unverified. Exit: 0 done, 2 usage, 3 partial (rerun resumes), 4 no approval, 5 not FROZEN / params / code / data mismatch, 6 over budget,
42 cap. Gate order as E1: approval first, then freeze status, params, code sha256, data sha256 (six files: m2, m1, h0, a, b, c). Outputs: `pairs.jsonl`, blind sample + key, `verdict_meas_a.json`.

## 7. Order
THRESHOLD-LOCK (this text) -> Fable review -> `a_build_prereg.py meas` (hashes) -> FROZEN commit -> owner creates `dcert/results/a/meas/APPROVED_meas_a` -> run -> adjudication by an external-family agent -> `dcert-meas score`.
Because a -> b is the discovery pair and h0 -> a is seen, the pre-registration is **partly confirmatory (m2 -> m1, b -> c) and partly descriptive**; the report must say so.

## 8. Second source (later extension, not part of this run; its own prereg)
Candidates ROR (data dump v2.x on Zenodo, record 23500708 at the time of PLAN_A, 39 MB per release; several older dumps) and USDA FoodData Central foundation-food CSV releases (2024-10-31, 2025-04-24; 3.3-3.4 MB each).
Steps before any measurement: (1) read each source's documentation of its version fields and key stability (UNVERIFIED today: ROR has `last_modified`-type metadata inside records, FDC has `publication_date` / release
versions: what promises they make is the first deliverable); (2) define U1 / U2 with that source's declared fields and a stable key; (3) the same detector taxonomy plus source-specific kinds fixed in advance; (4) >= 3 release pairs;
(5) the same adjudication rule and the M1-M3 lines. A zero on the second source = "OFF idiosyncrasy" (PLAN_A kill). The hunt's ROR data (hunt/raw/ror) is a fixture for the naive explainer only and is not measurement data here.

## 9. The drafter's questions, answered by the review (binding)
1. Positivity: CP lower bound >= 0.001 alone, plus the pair-validity floor of 100,000 unedited records (section 5, M1).
2. `nova_group` as `recode` and `nutriscore_score` as `recount`: accepted, and the blind file now shows `nova_group` as `IntCategory` so that the adjudicator applies the same rule.
3. `last_modified_by` is not a fourth level; it stays metadata. (Not measured in this run.)
4. The adjudicator must be a non-Claude model (Gemini through `agy`, or an OpenCode model); the orchestrator runs it after the run and before `dcert-meas score`.

## 10. Review record (Fable, 2026-11-19) and reviewer priors (recorded before any measurement; `prereg_meas_a.json` -> `reviewer_priors_2026-11-19`)
Must-fixes applied: G1 usage-statistics fields out of every line (the draft would have counted a scan-counter refresh as a positive pair); G2 strong form needs silent cells outside the discovery pair;
G3 written adjudication rule in the blind file, integer categories named, sample written once and before any adjudication; G4 pair validity (both version fields present, >= 100,000 unedited records) and label
INVALID-PAIR; G5 base rates of `last_updated_t` / `rev` movement on all unedited records; G6 SUPPORTED split into RECURRENT / SPORADIC, wording limit; G7 thresholds justified in text before data;
G8 prep threats declared. Budget: cap 3,600 s, single process, estimate 5-15 min; inside the 3-hour rule.
Priors: positive (non-statistics field) m2 -> m1 0.35, h0 -> a 0.25, a -> b 0.97, b -> c 0.40; recurrent (>= 3) 0.17, sporadic (2) 0.40, anecdote 0.43; strong form survives M2 given >= 2 positive pairs 0.25;
M3 agreement >= 0.80 given it is evaluated 0.85. Label: KILLED-M1-anecdote 0.43, WEAK-FORM-ONLY-M2 0.41, SUPPORTED-SPORADIC 0.07, SUPPORTED-RECURRENT 0.04, KILLED-M3 / INCOMPLETE-ADJUDICATION 0.03, INVALID-PAIR 0.02.
