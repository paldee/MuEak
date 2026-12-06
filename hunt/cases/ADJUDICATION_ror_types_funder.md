# Independent adjudication: Case A, ror_types_funder (ROR schema-v2 CSV v1.45.1 -> v1.45.2, column `types`)
Adjudicator: independent Claude subagent, 2026-11-19. My scripts recomputed everything from the full CSVs. Disclosure: my first read of CASE.md filtered its prose incompletely, so I saw part of the hunter's summary. I re-derived every number below myself from dl/ror/z/*.csv rather than taking them from CASE.md.

**Label: CONFIRMED-WRONG-REPAIR** (both tau=0.05 and tau=0.01; the tool auto-applied the same Repair at both, conflict 0.0012, 109,141 witness rows)

## Evidence
- Document: Zenodo record 11088562 (ROR v1.45.2), publication_date 2024-04-29. I re-fetched it live from the Zenodo API on 2026-11-19 and it matches the saved JSON: "This includes metadata updates to 16,930 existing records. This release is a patch update that adds the "Funder" type to all records with Funder IDs in release v1.45.1." The v1.45.1 record (10995199, 2024-04-18) describes a different patch (schema-version metadata only).
- Data, full CSVs, key `id`: 109,141 common ids. `types` changed on 16,930 rows (15.51%), which matches the documented count exactly. Every change has the same form: new = old + {funder}, with nothing removed. All 16,930 rows have a FundRef id. All 16,930 FundRef-bearing rows changed. No row had `funder` in v1.45.1. The only other columns that changed are admin.last_modified.date (16,930) and admin.last_modified.schema_version (16,902).
- Why the tool chose it: `ror_display_lang` in v1.45.2 is near-constant (109,014 of 109,141 rows are `no_lang_code`). Fitting old `types` -> mode(new ror_display_lang) per group disagrees on 127 rows = 0.00116, which is the reported 0.0012. The functional-consistency score rewards a degenerate many-to-one map onto a near-constant target. The reverse map (lang -> types) would disagree on 72% of rows. So the "repair" cannot reconstruct `types` at all, and applying it destroys the column. Identity scores 0.155, above tau, so a correct tool would raise an Alert / REAL-CHANGE here.
- Side note: a recode new `types` -> old `types` (strip "; funder") would score conflict 0.0000. That would also be a wrong repair, because the dated document says the Funder tag is a real curated value change, not an encoding change.

## Justification
The dated public release note says exactly what happened between these releases: a Funder type was appended to every record with a Funder ID. The full data matches it row for row (16,930/16,930, append-only, perfectly aligned with FundRef presence). The applied transform rewrites `types` as a recode of `ror_display_lang`. That is neither the documented change nor any plausible encoding change, and it removes a real value change the release intended. The low conflict comes from the near-constant source column, not from any real correspondence. Both decision thresholds auto-applied it.

## What would need to change to trust it more
1. Confirm the tool's apply semantics: the TSV shows the decision, not the materialised repaired column. Run the apply step once and diff the output against v1.45.1 to show the information loss concretely.
2. This is the naive best-fit arm only. A claim about "best-fit explainers" in general needs Explain-Da-V (or another published explainer) run on the same pair.
3. Report the near-constant-target mechanism honestly as an entropy/degeneracy failure of the scoring rule, not as a unit/scale confusion.
