# Case ror_types_funder — ROR schema-v2 CSV, v1.45.1 -> v1.45.2, column `types`
Status: CONFIRMED (independent adjudication: cases/ADJUDICATION_ror_types_funder.md, CONFIRMED-WRONG-REPAIR; adjudicator was a Claude subagent, not another model family, and saw part of this file).
Data: ROR data dumps, Zenodo concept record 6347574. v1.45.1 = record 10995199 (2024-04-18, v1.45.1-2024-04-18-ror-data.zip); v1.45.2 = record 11088562 (2024-04-29,
v1.45.2-2024-04-29-ror-data.zip); file used: *-ror-data_schema_v2.csv inside each zip. Key `id` (109,141 common ids). Fetched 2026-11-19 (UA research-evidence-bot).
Explainer: frozen naive arm (dcert crates at 9a7025c; binary sha256 85af91206905d21004a96c204f2ad6420791e6a84d3c5bbf2972f3709c03b344), run on the unmodified CSV pair, key id, tau 0.05 and 0.01.
Output (both taus): `types <- ror_display_lang via recode {archive->no_lang_code, archive; government->no_lang_code, ... }`, conflict 0.0012 -> REPAIR.
Documented truth: the Zenodo release description of v1.45.2 (raw/ror/zenodo_release_descriptions.json; https://zenodo.org/records/11088562): "metadata updates to 16,930 existing records. This release is a
patch update that adds the 'Funder' type to all records with Funder IDs in release v1.45.1."
Data check (repro.py): 15.51% of ids changed `types` (= 16,930/109,141 exactly); in 100% of them new types == old types + {funder}; 100% of them have a FundRef id.
Why the repair is wrong: ror_display_lang is 99.88% 'no_lang_code' (a near-constant column); the recode maps every old `types` value to it, so a repair view would replace the types column by a (nearly) constant:
the real change (a Funder tag appended on 15.5% of records) is neither explained nor restored, and the information in `types` is destroyed. Identity (no repair) conflicts on 15.5% > tau, so the degenerate fit wins.
Also seen (same mechanism, v1 CSVs, long gap v1.21 -> v1.74, tau 0.05): `types <- status via recode {Archive->active,...}` conflict 0.0194 (status 98% 'active'); Alert at tau 0.01.
Caveats: (1) naive arm only (Explain-Da-V not run); (2) the naive arm is the repo's own baseline, i.e. 'a best-fit explainer' in the sense of PLAN_A section 3; (3) the wrong target is a near-constant column,
so the failure is the 'few-category recode onto a near-constant target' ambiguity, not a unit/scale one; (4) a downstream user applying the repair would have lost the types column.
