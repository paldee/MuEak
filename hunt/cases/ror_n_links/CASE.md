# Case ror_n_links — ROR v1.74 -> v2.0, column n_links
Status: CANDIDATE-SUPPORTING (adjudicated CONFIRMED-WRONG-REPAIR at tau 0.05 but downgraded: n_links is a column I derived; not counted toward the stop rule). See cases/ADJUDICATION_ror_n_links_v1.74_v2.0.md.
Source: ROR data dumps, Zenodo concept record 6347574 (https://zenodo.org/api/records?q=conceptrecid:6347574). Versions: v1.74 (2025-11-24, record 17703052,
file v1.74-2025-11-24-ror-data.zip) and v2.0 (2025-12-16, record 17953395, file v2.0-2025-12-16-ror-data.zip). Fetched 2026-11-19. Key: ROR id (120196 common ids).
Explainer: naive arm (dcert crates at 9a7025c, binary sha256 85af9120...b344), tau 0.05, run on (a) my flattened tables (scripts/prep_ror.py, column n_links = len(links[])) and
(b) the native CSVs shipped in the same zips (run: runs/ror_native_*). Output (flattened): `n_links <- status via recode {0->active,1->active,2->active}`, conflict 0.0196
(identity conflict 0.334). Same at tau 0.05 on the clean pair (without the artefact column last_modified). At tau 0.01: ALERT (no repair).
Why wrong: documented truth = ror.readme.io/changelog/2024-04-11-schema-api-v2 (raw/ror/changelog_2024-04-11.html): "Website/domain information previously in links and wikipedia_url
have been combined into 1 parent field links". Data check (repro.py): v2.n_links == v1.n_links + [wikipedia_url present] for 100% of 120196 ids. The applied repair maps the
count column onto the near-constant status column (98.04% 'active'), an information-destroying many-to-one transform; the true change (+1 for records with a Wikipedia link) is not recovered.
Caveats (honest): (1) n_links is a column I derived from a nested JSON (the native CSV run is the check); (2) 'wrong' = the transform is not what happened and cannot restore
old values; a downstream user would get a silently wrong column; (3) only tau 0.05 (not 0.01); (4) the n_labels +1 recode and the types lower-casing recode are CORRECT repairs
(documented: v2 names carry ror_display with type label; v2 lower-cases controlled lists) and are not counted.
Mechanism: degenerate fit to a near-constant target column (few-category recode with an almost single-valued target) beats the identity because the real change touches 33% of rows.
