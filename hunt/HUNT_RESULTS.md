# SCHEMA-DRIFT one-day hunt: results (PLAN_A section 3)
Start 2026-11-19T00:01Z (log: HUNT_LOG.md). Explainer: frozen naive arm (dcert crates = commit 9a7025c, binary sha256 85af91206905d21004a96c204f2ad6420791e6a84d3c5bbf2972f3709c03b344, built via hunt/naive_runner), tau 0.05 and 0.01, no tuning. Explain-Da-V NOT run (needs Metanome+Foofah; not installable within 1 h).
Holdout / dcert/data/a never read. OFF not used as a hunt source.

## Stop condition that fired
Query budget (40 logged queries) exhausted and the plannable sources exhausted (ROR, FDC, WEO, OWID run; WDI archive and GLEIF not obtainable/over budget). Not 3 cases; not 8 h. Wall time (agent clock) roughly 2 h, most of it waiting on cpucompute.lock held by another job. Downloaded about 460 MB of the 600 MB cap (ROR zips ~387 incl. one 21 MB zip deleted unused, FDC 16, WEO 19, OWID 59); raw/derived data deleted afterwards (dl/, derived/ not committed).

## Cases
| id | status | summary |
|---|---|---|
| ror_types_funder | CONFIRMED (independent adjudication, same model family, see caveat) | ROR schema-v2 CSV v1.45.1 -> v1.45.2 (Zenodo 10995199 / 11088562). Release note: Funder type added to 16,930 records. Naive (tau 0.05 and 0.01) REPAIRS `types <- ror_display_lang` recode (conflict 0.0012; target 99.88% 'no_lang_code'). Identity conflict 0.155. Data match the note exactly (16,930/16,930 append-only). Mechanism: degenerate many-to-one recode onto a near-constant column beats identity when a real change touches > tau of rows. Same failure on v1 CSVs v1.21 -> v1.74 (`types <- status`, tau 0.05 only). |
| ror_n_links | CANDIDATE-SUPPORTING (wrong repair at tau 0.05, not counted) | ROR v1.74 -> v2.0, derived column n_links; `n_links <- status` recode. Documented v2 merge of links+wikipedia_url. Derived-column caveat: not a published column; same mechanism as above. |

Level-1 confirmed count: 1 (of 3 needed for the early stop; prior 0.15 for >= 1).

## Non-cases (examined, recorded for the denominator)
FDC foundation 3 consecutive release pairs (208-210 cols): 0 repairs. ROR v1.73->v1.74 (15 flattened cols): 0 repairs. ROR native v1.74->v2.0: correct renames; degenerate all-null v1 columns (admin1/admin2.code <- status) rejected as artefact. ROR native v2.0->v2.15: 0 repairs. ROR v1.21->v1.74 `geonames_city.id` NULL->130697: harmless no-op. WEO Oct2018->Oct2019: full table crashed the naive arm (INT64 overflow); pre-declared subsets: Estimates-Start-After ALERT (not repaired), 44 year columns all ALERT, 0 repairs. OWID energy-data 4 commit pairs (after dropping 2 overflow columns): 0 repairs. Level-2 incidents found (motivation only): BEA 2018 thousands<->millions table units; JPY x100 bugs; ISIMIP kg/t-ha. No unit/scale/swap case found on real public pairs.

## Honest reading
(c) is not closed with zero: one real, documented, independently adjudicated wrong repair exists, but it is a near-constant-target degeneracy of the naive scoring rule, not an ambiguous unit/scale/swap case, from one source, with the naive arm only (no published explainer). A rate cannot be claimed (1 of ~6 pairs x ~100 columns). The crashes (INT64 overflow) are an engineering finding in the arm. Adjudicator caveats: same model family; saw part of CASE.md; the repair was not materialised and diffed.
Files: HUNT_LOG.md, cases/*/{CASE.md,repro.py,STATUS.txt}, cases/ADJUDICATION_*.md, raw/ror (small extracts, release notes), runs/*.tsv (tool outputs), scripts/prep_*.py, naive_runner/.
