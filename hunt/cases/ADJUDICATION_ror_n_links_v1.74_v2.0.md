# Independent adjudication: Case B, ROR v1.74 -> v2.0, derived column `n_links`
Adjudicator: independent Claude subagent, 2026-11-19. My scripts recomputed the counts from the full JSON in dl/ror/*.zip (v1.74 v1-schema JSON vs v2.0 JSON).

**Label: CONFIRMED-WRONG-REPAIR at tau=0.05** (the tool auto-applied `n_links <- status via recode {0->active,1->active,2->active}`, conflict 0.0196, 120,196 rows). At tau=0.01 the tool returned Alert, which is the correct behaviour (no wrong repair at that threshold).
**Derived-column caveat: yes, downgrade the evidentiary weight. Treat this as a supporting/secondary case, not a headline case.** The label itself does not change.

## Evidence
- Document: ROR changelog "Schema & API v2", dated 2024-04-11. I re-fetched it live on 2026-11-19 and it matches the saved HTML: "Website/domain information previously in `links` and `wikipedia_url` have been combined into a 1 parent field `links` with subfields `type` and `value`." Together with the Zenodo descriptions (v1.74, 2025-11-24: files in schema v1 and v2; v2.0, 2025-12-16: schema v2 only), this establishes that a v1-file -> v2-file comparison crosses this structural change.
- Full data: 120,196 common ids, all from v1.74. Identity conflict is 0.3337. v2 n_links == v1 n_links + has_wikipedia_url on 99.998% of rows. v2 website-typed link count == v1 links count on 100%. v1.74's own schema_v2 file has the same n_links as v2.0 on 99.999% of rows. So the shift comes from the schema format, not from curation between releases. The 2,000-row sample agrees (34.1% changed, all of them +1 where a wikipedia_url existed).
- Why the tool chose it: v2.0 `status` is 98.04% `active`. Mapping old n_links -> mode(status) disagrees on exactly the non-active share, 0.019626, which is the reported 0.0196 and falls under tau=0.05. It is the same degenerate near-constant-target fit as Case A. `status` has no semantic relation to link counts.

## Justification
The dated changelog says what happened: v2 `links[]` now also holds the wikipedia link that v1 kept in `wikipedia_url`, so a raw count of `links[]` goes up by one wherever a Wikipedia URL exists. The full data confirms this almost exactly. The real explanation would be "old n_links = count of new links with type=website" (or new n_links - has_wikipedia). The applied transform instead replaces the count with a recode of the record's status, which says nothing about links. The publisher made no value change here, only a structural one. But the applied repair is still not what happened and would erase the column, so it is a wrong repair at tau=0.05.

## Derived-column caveat (why downgrade)
- `n_links` is not a published column. The hunter defined it (count of `links[]`), and the drift exists only because that naive flattening does not filter by `type`. A better flattening (separate website/wikipedia counts, as ROR's own CSVs publish in links.type.website / links.type.wikipedia) removes the drift. The case therefore partly measures the analyst's derivation, and there is a forking-paths risk in choosing which derived columns to build.
- The correct explanation (a type-filtered count) is not even in the tool's candidate space over the flattened table. This is a candidate-space gap plus a degenerate-scoring failure, rather than a misreading of a documented publisher value change.
- So the mechanism evidence (a near-constant target wins under the functional-consistency score) is valid and independently reproduces Case A, but the case should not be counted as an independent real-world wrong repair on published data.

## What would need to change to trust it more
1. Pre-register the flattening rule (or reuse ROR's published CSV columns) before running the tool, and show the same failure on a published column.
2. Show the materialised repaired column (apply step), as for Case A.
3. Run a non-naive explainer (e.g. Explain-Da-V) on the same pair.
4. Report it alongside Case A as the same mechanism (degenerate recode onto a near-constant target), not as a second independent mechanism.
