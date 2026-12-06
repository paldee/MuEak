# Novelty audit of FABLE_DESIGN.md (2026-11-18)
Auditor: independent, no stake in the designs. Scope: Designs A/B/C, risk layer 2.4, identifiability map 2.5, benchmark plan 3.
Method: every [NV] citation checked by fetching the primary page/PDF or an API record; snapshots in `evidence/raw/novelty/` (each has a `.meta` sidecar with URL + fetch date; UA `research-evidence-bot`, no identity sent; no blocks were hit except where noted).
Labels: NOVEL-search-level (not found by the queries listed; says nothing beyond search) / PARTIALLY-PRIOR / PRIOR-WORK-EXISTS / UNVERIFIED.
Reading depth is stated per source. Full-text extraction was done locally with pypdf for Affidavit, Explain-Da-V, TDE.

## 1. Headline: the two flagged threats are real
**Affidavit = Fink, Meilicke, Stuckenschmidt, "Explaining Differences Between Unaligned Table Snapshots", EDBT 2020** (VERIFIED-SOURCE, full text read; `affidavit_edbt2020.pdf`).
- Explains differences between two snapshots of one table (insertions, deletions, *updates*) by **inducing value-transformation functions**; works without knowing the record alignment ("unspecified or modified primary keys"). Running example learns `Val: x -> x/1000` (a unit-style scale) and a date replacement.
- Function family (their Table 1): identity, constant, numeric addition, numeric division, string prefix/trim/mask, uppercase, value mappings (recodes). Extensible by a Java interface; future work names TDE-style corpora and a variant "without knowledge of the schema alignment" (renames not supported).
- Tolerates records that are inserted/deleted/noisy (a noise parameter, sampling with a confidence level rho), picks the **minimum-description-length** explanation, proves NP-hardness. States verbatim that "it is in general impossible to be sure about the correct explanation": there are always several; it returns the simplest. **No refusal output, no surviving-hypothesis set, no wrong-fix bound.**
- Evaluated on FD-benchmark datasets with *synthetic* transformations/noise (flights, chess...). No real version history.

**Explain-Da-V = Shraga & Miller, arXiv 2301.13095 (Jan 2023, PVLDB tech report)** (VERIFIED-SOURCE, full text read; `explaindav.pdf`).
- Explains changes between two dataset versions by data transformations. **Assumes the attribute match is given and tuples with the same identifier are the same entity** (i.e. exactly Design A's paired witnesses). Numeric changes: **linear regression (Lasso/Ridge) from origin columns**, so affine/unit/scale changes are fit; categorical via decision trees; text via extended Foofah. Handles add/remove attributes and tuples.
- Introduces measures validity / generalizability / explainability (conciseness, concentration); picks among candidate explanations by ranking and an optional early-stop quality condition. Benchmark: 5 version-sets, 342 versions, 1702 changes (IMDB, NBA, Wine, Iris, Titanic; constructed changes, not upstream release history). Code stated at github.com/shraga89/ExplainDaV (not fetched).
- Explicitly "assumes discovery of related tables has been done"; **no abstention, no uniqueness/coverage certificate, no natural-mutation model, no downstream-query replay, no error-rate bound.** It does not claim to be safe to apply automatically.

Other prior art found for the *fit*: TDE (He et al., SIGMOD 2018/PVLDB 11(10)) searches code corpora for transformation programs from input/output examples and explicitly covers **unit conversion** (its own benchmark has 50 unit-conversion tasks; read in full text); Auto-Transform (PVLDB 13(11) 2020, bibliographic only, body not read: pdf truncated twice); Foofah (SIGMOD 2017); Auto-Pipeline (PVLDB 2021 / arXiv 2106.13861); **Data-Diff theory, arXiv 1801.06258 (2018)**: shortest UPDATE...WHERE...SET script transforming a dataset into its next version, with complexity classification (abstract read only).

Consequence: **K4 is partially triggered.** The paired-witness transform fit, the conflict counter and "tolerate some revised rows" are all PRIOR-WORK-EXISTS. K4 as written ("certificate + abstention + wrong-repair rate in Affidavit/Explain-Da-V") is NOT triggered: none of them has those. So the mechanism paper dies only if the surviving parts (below) are judged incremental.

## 2. Per-component labels
| Component | Label | Closest works | What remains ours (the exact differentiator) |
|---|---|---|---|
| A1 paired-witness transform fit (median ratio / Theil-Sen / contingency recode / sentinel) + conflict counter | **PRIOR-WORK-EXISTS** | Explain-Da-V (aligned tuples, linear regression, decision trees); Affidavit (noise-tolerant function induction incl. numeric division, value maps); TDE (unit conversion by example); Data-Diff 1801.06258 | Nothing in the fit itself. Only the **column-pair/sigma graph with rename+unit factorised** is not in Affidavit (which assumes same schema and lists attribute renaming as future work) but Explain-Da-V takes the attribute match as input. So: rename+value-transform *joint* inference = NOVEL-search-level but small; treat as an engineering extension. |
| A1b tolerance tau_k from representation quantum (exact DECIMAL/i128, half-quantum) | NOVEL-search-level | none found; Affidavit/Explain-Da-V use sampling/regression error | Rounding-lattice-exact tolerance is a real detail difference; minor. |
| A2 acceptance conditions: explained fraction >= 1 - rho_a+ (history-derived mutation envelope), coverage clauses, **uniqueness modulo Q-equivalence** | **PARTIALLY-PRIOR** | Affidavit (noise parameter, "several valid explanations -> MDL"); Explain-Da-V (ranking, validity/generalizability); version spaces (concept learning; NOT fetched, UNVERIFIED as citation) | Affidavit chooses the simplest among equals; we refuse when two non-Q-equivalent members survive. A history-calibrated mutation envelope and coverage conditions are NOT in either paper (text-level for Affidavit and Explain-Da-V; not searched beyond them). |
| A2b three-valued output PASS / REPAIR / QUARANTINE with the surviving hypothesis set as diagnosis | **NOVEL-search-level, thin** | Affidavit/Explain-Da-V return one explanation; selective prediction/abstention is generic (RTS 2501.10858 abstains in text-to-SQL); AegisFlow has a regression rate but no refusal contract (ledger row/close hits) | The contract "refuse and emit the set of explanations still consistent" for value-level version changes was not found. Conceptually obvious; defensible only together with measured wrong-repair rate. |
| A3 query replay clause (registered Q, exact arithmetic) | **PARTIALLY-PRIOR** | AegisFlow shadow replay (ledger); Datafold Data Diff (value-level compare, vendor page fetched: tool compares datasets "with value-level precision", does not infer transforms); Fagin et al. quasi-inverses, where mappings are identified when source instances are equivalent *for data exchange* (TODS 2008 / PODS 2007, DOIs 10.1145/1366102.1366108, 10.1145/1265530.1265548; content only from search snippets and Crossref, UNVERIFIED in detail) | Using a registered *consumer query set* as the equivalence that licenses an auto-repair, with exact-arithmetic rounding bound, is not seen in the transform-explanation papers. The idea of "equivalence relative to what queries can observe" has data-exchange precedent: cite it, do not claim it. |
| B impossibility / identifiability results (scale vs natural change within kappa; recode with equal frequencies; swap with exchangeable columns) | **NOVEL-search-level but elementary; UNVERIFIED completeness** | Distribution matching (Zhang SIGMOD 2011, Valentine, 2407.09885 KS matching, all ledger-verified bibliographically); Failing Loudly (shift detection without attribution). No search turned up marginal-only *repair* impossibility statements. | The statements are two-sample-test power facts specialised to the transform algebra. Design's own label (workshop-level) is accurate. Only useful as the "what cannot be done" part. |
| C cross-column invariant certificate; stabilizer criterion Stab_G(I) | **PARTIALLY-PRIOR / mostly UNVERIFIED for the novel part** | Conformance Constraint Discovery (Fariha et al., SIGMOD 2021, 10.1145/3448016.3452795: learned arithmetic constraints to flag non-conforming tuples); Denial constraints (Chu-Ilyas-Papotti VLDB 2013); HoloClean (VLDB 2017); Daikon (Ernst et al., ICSE 1999 / TSE 2001). Existence verified by Crossref only; no body read | Solving for a column-level transform that restores the invariants and the stabiliser (indistinguishable-hypothesis group) condition were not found; search was limited to bibliographic lookups, so this is search-level at best. Design is right that C is not a headline. |
| Risk layer 2.4 (Clopper-Pearson on held-out episodes; LTT; error decomposition) | **PRIOR-WORK-EXISTS for the statistics; decomposition NOVEL-search-level** | Learn-then-Test (Angelopoulos, Bates, Candes, Jordan, Annals Applied Stat. 2025, Crossref 10.1214/24-aoas1998); Conformal Data Cleaning (Jaeger & Biessmann, AISTATS 2024; abstract read: calibrated per-column imputation models, error detection by prediction sets, coverage-level control, not a wrong-repair bound); RTS 2501.10858 and ODIN (text-to-SQL); a 2025/26 MDPI Mathematics paper with layer-wise conformal calibration for LLM data correction (only search snippet seen: UNVERIFIED) | Nobody found bounding the *rate of applying a wrong value-transform repair* for schema/version drift. The (1)/(2)/(3) split with "(3) out-of-algebra is uncontrollable" is honest and not seen elsewhere. |
| Identifiability map 2.5 (families x evidence tiers, quotient by consumer stabiliser) | **PARTIALLY-PRIOR** | Quasi-inverse / schema-mapping inversion theory (Fagin et al.); Affidavit's own remark that the correct explanation cannot in general be determined | A map specific to value-transform families x evidence tiers (witness / invariant / marginal) was not found. Data-exchange theory covers the "equivalent for the consumer" quotient in a different object (schema mappings, not data-version transforms). Risk that a reviewer from the data-exchange community calls the quotient known. |
| Benchmark: null episodes = real untouched batch pairs, injected taxonomy, out-of-algebra families, leave-one-family-out, real positives from release notes | **PARTIALLY-PRIOR** | Explain-Da-V benchmark (342 versions, 1702 changes; constructed, not release history); Valentine fabricated pairs (ledger row 7); 2407.09885 (real 12-year open-data versions with 416 documented naming/column changes, abstract + HTML read; ground truth distribution not confirmed); EvoSchema 2603.10697 (NL2SQL); Affidavit (synthetic on FD datasets) | Real natural revision as *hard-negative nulls* with injected positives and measured false-quarantine/wrong-repair rate was not found. A real-positive set from upstream release notes (TLC/OFF/WDI) was not found either. This is the strongest search-level novelty, but it is a measurement contribution. |

## 3. Other [NV] claims in FABLE_DESIGN.md that bear on novelty
| [NV] item | Status now |
|---|---|
| Affidavit | VERIFIED-SOURCE, see section 1 (EDBT 2020). |
| Explain-Da-V | VERIFIED-SOURCE, see section 1. |
| data-diff tools (Datafold, dbt audit_helper, Recce) | Datafold page fetched (`datafold_immutable.html`): Data Diff = value-level comparison; no transform inference. audit_helper and Recce: UNVERIFIED (not fetched). |
| version space as citation | UNVERIFIED (no primary source fetched; classic concept-learning term, no claim made on it). |
| Conformance constraints, denial constraints, Daikon, HoloClean | Exist (Crossref). Content not read. |
| LTT/CRC | LTT verified bibliographically (Annals of Applied Statistics 2025). CRC not checked. |
| AVH public code "none known" | not checked. UNVERIFIED. |
| schema-mapping/data-exchange equivalence and certain answers | Exist (Fagin/Kolaitis/Popa/Tan line; Crossref + search snippets). Confirms the pre-emption risk flagged in 2.5. |
| WDI/TLC/OFF "real positives" | not in scope here; a benchmark-availability question, not novelty. |
Additional not-searched-for but relevant found: Bonifati/Mecca/Papotti/Velegrakis "Discovery and Correctness of Schema Mapping Transformations" (2010, Crossref only), Auto-Pipeline 2106.13861.

## 4. Search log (all 2026-11-18)
Engines: (X) arXiv API `export.arxiv.org` relevance top 8; (C) Crossref API; (W) built-in WebSearch (generic engine). 0 hits means the engine returned nothing. Files are `evidence/raw/novelty/<name>`.
| id | query | engine | outcome |
|---|---|---|---|
| s1 | all:"explaining differences" AND all:snapshots | X | 0 |
| s2 | all:Affidavit | X | 1805.04129 (unrelated: public officials' affidavits) |
| s3 | all:"Explain-Da-V" | X | 2301.13095 |
| s4 | all:"dataset versions" AND explain AND changes | X | 2301.13095 |
| s5 | all:"transform data by example" | X | 0 |
| s6 | table transformation by example synthesis | X | 1611.07502 (component-based table synthesis, 2016), 2307.07965 (PBE made easy) |
| s7 | all:"data diff" AND tables | X | 0 |
| s8 | all:"unit conversion" AND tabular | X | 0 |
| s9 | schema evolution AND data versioning | X | 2406.11227, 2512.09762 (version management, not explanation) |
| s10 | conformal AND "data quality" | X | noise only |
| s11 | conformal AND "entity matching" | X | 0 |
| s12 | "record linkage" AND transformation AND values | X | noise (2603.22954) |
| s13 | "column mapping" AND "dataset versions" | X | 0 |
| s14 | "schema matching" AND "value transformation" | X | 0 |
| s15 | "data transformation" AND "dataset versions" AND changes | X | 2301.13095 |
| s16 | "open food facts" | X | 3 ML/nutrition papers; no version-evolution benchmark |
| s17 | "table versions" AND transformation AND explain | X | 0 |
| s18 | "data diff" AND versions AND transformation | X | **1801.06258 Data-Diff theory** |
| s19 | "schema drift" AND unit AND conversion | X | 0 |
| s20 | program synthesis table versions | X | noise |
| s21 | "Auto-Pipeline" | X | 2106.13861 |
| s22 | conformal AND "schema matching" | X | 0 (consistent with ledger G5) |
| c_affidavit, c_aff_b, c_aff_c | Affidavit / explaining differences unaligned snapshots | C | no hit (Crossref lacks EDBT 2020 openproceedings papers) |
| c_tde, c_autotransform, c_foofah | TDE, Auto-Transform, Foofah | C | found, DOIs in files |
| c_unit | unit conversion inference between columns | C | noise (no relevant work) |
| c_datadiff | explaining changes between table versions | C | noise (Why-Diff for workflow runs, 2017) |
| c_conf, c_ltt | conformal risk control data cleaning; Learn then Test | C | LTT found; no data-cleaning repair guarantee paper |
| c_schemaevo | schema evolution verified data migration | C | NoSQL migration work (Klettke 2016, DKE 2024); nothing certified at value level |
| c_xform | instance-level value transformations between matched records | C | Bonifati et al. 2010, older instance-based matching |
| c_conformance, c_holoclean, c_dc, c_daikon, cr_* | bibliographic checks | C | exist |
| W1 | Affidavit "Explaining differences between unaligned table snapshots" VLDB | W | no exact hit (wrong venue guess) |
| W2 | Affidavit table snapshots explanation transformation functions unaligned | W | EDBT 2020 paper_55.pdf |
| W3 | silent unit change / scale change between versions, matched records | W | no method for it; points to value-level diff + key join (a design suggestion, not a source) |
| W4 | conformal / learn then test / risk control data cleaning repair guarantee | W | Conformal Data Cleaning AISTATS 2024; MDPI Math 14(10):1599 (snippet only) |
| W5 | benchmark real dataset version evolution OpenFoodFacts / NYC taxi / census | W | Explain-Da-V benchmark, EvoSchema; no real-release benchmark |
| W6 | schema mapping adaptation certain answers quasi-inverse | W | Fagin/Kolaitis/Popa/Tan line |
Not found does not mean absent: search-level only, engines US-only and generic. Dblp not used (blocked per ledger). Fetch failures: pubs.dbs.uni-leipzig.de/se/node/639 (000, no connection), Auto-Transform PDF truncated twice (body unread, removed), TDE PDF truncated once and refetched over https (ok).
Coordination note: this audit did not contact anyone.

## 5. Spot-audit of 5 random ledger rows (seeded random.sample, seed 20261118 -> rows 2, 3, 7, 11, 21)
| row | ledger claim | check against snapshot | result |
|---|---|---|---|
| 2 (2512.23737) | published 2025-12-24, IJCST 13(6); "by up to 45%", ~25%, >70% manual interventions | arXiv XML: published 2025-12-24, journal_ref IJCST Vol 13 Issue 6 Dec 2025; abstract text exactly as quoted ("up to 45%", "approximately 25%", "over 70%", "public enterprise-style datasets") | AGREE (arXiv title is "Governing Cloud Data Pipelines with Agentic AI"; ledger omits the title, harmless) |
| 3 (2507.13892) | Kramer et al. vision, three levels | XML: 2025-07-18, "We envision three levels of next generation data engineering pipelines" | AGREE |
| 7 (Valentine) | four scenarios, principled fabrication process, open-source suite | abstract text matches all three phrases | AGREE |
| 11 (ODIN) | conformal yes, abstention 0 hits, "24 hits" | my count over the HTML snapshot: 0 abstain/abstention (agrees); "conformal" 28 case-insensitive (14 lower + 14 capitalised), not 24 | AGREE on the substantive claim; hit count differs by counting rule (minor) |
| 21 (Rabanser) | NeurIPS 2019, two-sample tests best baseline | NIPS page abstract: "a two-sample-testing-based approach, using pre-trained classifiers for dimensionality reduction, performs best" | AGREE |
Result: 5/5 agree (one trivial count discrepancy). The ledger quality looks sound at the level audited (abstract-level).

## 6. Verdict
**Is Design A publishable as more than "known technique applied"? As a mechanism paper: no.** Affidavit (EDBT 2020) and Explain-Da-V (2023) already contain paired/aligned or unaligned transform induction with numeric scaling, value maps and noise tolerance; TDE covers unit conversion by example. A reviewer who knows them will see A1-A2 fit as a re-implementation. What survives is not the fit but (i) a **safety contract**: acceptance only when the explanation is unique up to what registered consumers can observe, otherwise refuse and emit the surviving set; (ii) a **history-calibrated model of natural mutation** of witness facts; (iii) an **empirical wrong-repair rate with a stated bound and an honest out-of-algebra residual**; (iv) a **benchmark built on real revisions as hard negatives**. Each is NOVEL-search-level, none is deep alone; together they are a plausible applied-database / data-quality journal paper (not a top-venue mechanism paper). The design's own estimate (P(Q1) about 0.25-0.30) looks slightly generous after this audit; I would put the mechanism-only paper at the low end and the measurement+contract paper as the realistic target.

**Single framing that maximises defensible novelty:** "*From explaining to certifying: when is it safe to auto-apply an inferred value transformation between dataset versions?*" That is, position Affidavit/Explain-Da-V as the explanation layer you reuse (even as baselines; Explain-Da-V has public code) and claim only the certification layer: uniqueness modulo consumer-observable equivalence, refusal with the surviving hypothesis set, calibrated natural-mutation envelope, measured wrong-repair rate on real version history. Make the benchmark the load-bearing contribution; the identifiability map is supporting theory, cited against quasi-inverse/data-exchange literature.

**Claims that must be dropped or rewritten**
1. That the witness-based transform fit, median-ratio/Theil-Sen scale inference, recode by contingency table, or conflict counting is new (Affidavit, Explain-Da-V, TDE, Data-Diff).
2. "No learning / closed-form" as a novelty point (it is a difference of method class, not of capability).
3. Any "first to explain/repair dataset changes with transforms between paired versions" wording.
4. Any novelty claim for Clopper-Pearson / LTT / conformal use (and do not say "no conformal work in data cleaning": Conformal Data Cleaning, AISTATS 2024, exists; say none found that bounds the wrong-transform-repair rate).
5. "First to measure wrong fixes" (already dropped for AegisFlow; keep dropped).
6. Q-equivalence / consumer-relative stabiliser as an original idea without citing quasi-inverse/data-exchange equivalence.
7. Section 2.5 claim that the map is "the" thesis unless the data-exchange read (still UNVERIFIED in content) shows it is not subsumed; keep it as a conditional claim.
8. Design B and C as independent contributions (agreed by the design itself; C has Conformance Constraints, B has distribution matching).

**Obligations created:** add Affidavit, Explain-Da-V, TDE, Auto-Transform, Foofah, Data-Diff (1801.06258), Conformal Data Cleaning, quasi-inverse papers to the related work; run Explain-Da-V (and Affidavit if code exists: not checked) as the headline baseline per the design's own plan; the naive-paired baseline in K5 should *be* an Explain-Da-V-style regression, since that is the real prior art.
Limits of this audit: bodies of Auto-Transform, Data-Diff, Conformal Data Cleaning, quasi-inverse papers, conformance constraints were not read; claims about them rest on abstracts/search snippets and are labelled accordingly.
