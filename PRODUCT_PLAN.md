# SCHEMA-DRIFT: product plan (Fable supervisor, 2026-11-18)
Direction set by the owner: **a working tool first** (Rust), benchmark = its evaluation, paper = a by-product of the working system.
Inputs read: `AGENTS.md`, `FABLE_DESIGN.md`, `reviews/NOVELTY_AUDIT_2026-11-18.md`, `e0/RESULTS_E0.md`, `evidence/EVIDENCE_LEDGER.md`,
`ideas/KATGPT_AND_KB_TRANSFER.md`. Nothing was run or coded for this file. Status of every statement: plan only.
Citations: items in `evidence/` or the novelty audit are verified at the depth stated there; everything tagged **[NV]** is recalled from
memory and must go through the evidence process before it is cited anywhere. All performance figures below are **targets, not measurements**.
Working name: `dcert` ("drift certificate"). The name is a placeholder (no trademark/crate-name check done [NV]).

## 1. One-liner and user story
**One-liner.** `dcert` is a gate between two deliveries of a table: it tells you *what representation change happened* (rename, unit,
calendar, recode, sentinel, swap), **repairs it automatically only when the explanation is provably the only one your downstream queries
could distinguish**, and otherwise quarantines the batch with the list of explanations still standing. Real business change passes untouched.

**User.** A warehouse data engineer who owns a nightly `orders` load and a revenue report. Upstream teams change things without telling them.

| E0 scenario | Today (E0 measured: typical S1 suites; careful S3 suite) | With `dcert` (intended decision; to be demonstrated in M1) |
|---|---|---|
| D1 rename `price` -> new name, old column all NULL | S1 passes in GE/dbt/Soda (range checks ignore NULL); report -100%. S3 fires "schema changed", no diagnosis | **REPAIR**: witness values identical under another name, unique column matching; repair view restores `price` |
| D2 baht -> satang (x100) | everything fires, but as "out of range"; engineer must guess why | **REPAIR**: scale 100 (in vocabulary), unique, lossless; view divides by 100 |
| D3 CE -> BE (+543 years) | S1 silent, report window empty (-100%); S3 date-window check fires | **REPAIR**: year offset 543 on all witnesses |
| D4 status recode | GE fails; dbt/Soda ERROR on type comparison (engine-specific) | **REPAIR** if the map is a function, injective and every old code is observed; else **QUARANTINE** with the partial map |
| D5 NULL -> sentinel (-1, 'N/A') | fires only because -1 trips a range check | **REPAIR**: sentinel -> NULL when the sentinel never appears as a legitimate reference value; else QUARANTINE |
| D6 width <-> height swap | silent in all hand-written suites | **REPAIR** when the swap is the unique zero-conflict matching; if ambiguous and no registered query reads either column: PASS for the gate, column flagged `uncertified` (never silently rewritten) |
| D7 column dropped | S1 silent | **QUARANTINE** if any registered query reads it; otherwise PASS with a note |
| D8 rename + unit | S1 silent (-100%) | **REPAIR**: matching and value transform are separate factors, both unique |
| D9 gross -> net (x0.93) | silent in 7 of 8 suites, report -7% | **QUARANTINE**: "uniform factor 0.93 on already-delivered facts, not a known unit"; never auto-repaired (definition change) |
| H1 real price +8% | pandera false alarm | **PASS**: already-delivered orders are unchanged; the rise lives in new rows, which are never used to infer a transform |
| H2 real volume +30% | S3, pandera, GE-S2b false alarm | **PASS**: same reason |

Honest limits of the story, stated up front:
- The table above needs **witnesses** (rows of the same fact present in both deliveries: re-delivered windows, snapshots, dimension tables,
  recurring entities). On a purely append-only feed with no cross-column invariant, D9 is **not detectable** by `dcert` either (marginal
  tier: 0.93 and a real 8% move are the same object; FABLE_DESIGN 2.B). The report then says which evidence tier was available.
- A uniform exact +8% applied to *every existing* row of a price dimension table is quarantined ("factor 1.08, not a unit"). We count
  that as a false quarantine in the evaluation; the engineer acknowledges it once (`dcert ack`) and it becomes part of the baseline.
- The E0 generator as written reuses `order_id` 1..N across unrelated seeds: those are **not** witnesses. M1 must extend the generator
  with a real overlap window; and the engine must reject fake keys (section 2, key validity).

## 2. What the tool does end-to-end
### 2.1 Inputs
- **Reference** `R` (last accepted delivery or a trusted window) and **new** `N`: Parquet, CSV, a DuckDB file/table, or a Postgres table
  via DuckDB's Postgres scanner extension [NV: extension capability not checked for our use]. Everything is read through DuckDB.
- **Key** (optional): declared, or discovered (column set unique in both, containment >= theta). **Key validity test**: on joined rows, a
  majority of columns must agree exactly; otherwise the "key" is a reused surrogate and the witness tier is disabled for this pair.
- **Registered downstream queries** `Q` (optional): SQL files over reference column names (dbt models can be exported to SQL). If no `Q`
  is given, `Q` = "every column, exact" (strictest contract: any ambiguity quarantines).
- **History** (optional but recommended): previous accepted pairs, used only to calibrate the natural-mutation envelope `rho+` per column.
- **Config** `dcert.toml`: transform vocabulary additions, `m_min`, policy (`repair: off | view | materialize`), acknowledged changes.

### 2.2 Engine
1. **Detect** (cheap, no novelty claimed): schema diff, Parquet footer statistics as a necessary-condition prefilter, exact column digests
   to mark columns "unchanged" quickly. Unchanged columns exit here.
2. **Hypothesise**. A hypothesis is `(sigma, {g_j})`: a column matching (rename / swap / drop / add) plus one value transform per matched
   column from a typed algebra: numeric `round_d(c*x+b)` with a named unit vocabulary; temporal (year offset, k x 900 s, epoch unit,
   day/month order); categorical injective recode; NULL <-> sentinel; identity.
   **Honesty note: this layer is prior art.** Fitting value transforms between paired versions is what Affidavit (EDBT 2020) and
   Explain-Da-V (arXiv 2301.13095) do, and TDE covers unit conversion by example (novelty audit section 1). We re-implement those
   fits in Rust in closed form (median ratio, Theil-Sen, contingency table) restricted to the typed algebra, and we expose a
   `Proposer` interface so an external explainer (Explain-Da-V's code [NV: public repo stated in the paper, not fetched], an LLM, or a
   human) can submit hypotheses as JSON. **Every proposal, whatever its source, is untrusted until certified.** Joint rename+transform
   inference is a small engineering extension (Affidavit lists renames as future work; Explain-Da-V takes the match as input).
3. **Certify** with the best evidence tier available, in fixed order:
   - **Tier A, paired witnesses**: count conflicts on witness rows with a representation-exact tolerance (0 for integer/DECIMAL,
     half-quantum for rounded decimals). Fit on one half of the witnesses, certify on the other half.
   - **Tier C, cross-column invariants** mined from history (`total = sum of parts`, `kJ ~ 4.184 kcal` [NV until checked on data]):
     solve for the transform that restores them. Known technique for detection (Conformance Constraints, SIGMOD 2021); we use it as evidence.
   - **Tier B, marginals with a history envelope**: only large, unambiguous changes (x100, +543 years, epoch unit, sentinel point mass).
   - **Mixed-regime check**: compare non-witness rows against witness rows inside `N`; a representation split (only new rows changed)
     yields QUARANTINE, never REPAIR.
4. **Safety contract** (the part that is ours). A hypothesis `h` is certified iff all hold:
   (i) explained fraction of witnesses >= 1 - `rho+` (history-calibrated natural mutation; default `rho+` = 0 when there is no history);
   (ii) coverage: `m >= m_min`, non-degenerate support, every old code observed, recode is an injective function;
   (iii) **uniqueness modulo `Q`**: no other hypothesis satisfying (i)-(ii) gives a different result on any registered query
   (idea has precedent in data-exchange quasi-inverses; cited, not claimed);
   (iv) lossless inversion (rounding loss below half the reference quantum);
   (v) replay: every `Q_i` on reference witnesses equals `Q_i` on repaired witnesses under exact arithmetic.
5. **Decision**: **PASS** (identity is consistent) / **REPAIR(h)** (contract holds, identity excluded) / **QUARANTINE** (anything else,
   with the surviving hypothesis set or "nothing in the algebra explains this"). Ties are refusals. Per-column decisions roll up to a
   batch verdict: any QUARANTINE on a column read by `Q` quarantines the batch.

### 2.3 Outputs
| output | content | when |
|---|---|---|
| `verdict.json` | decision per column and per batch, hypothesis, evidence tier, witness count `m`, conflicts, `rho+`, surviving set, which contract clause failed, input digests, tool/config version | always; exit code 0 PASS / 10 REPAIR / 20 QUARANTINE / 2 error |
| `report.html` + `report.md` | "what changed, the evidence (sample witness pairs, counts), why it is safe or why we refused, what to do next" | always |
| `repair.sql` | `CREATE VIEW <table>__repaired AS SELECT g^-1(...) AS <reference name> ...` | REPAIR only |
| Arrow/Parquet rewrite | materialised repaired batch | REPAIR and `repair = materialize` only |
| quarantine table | the raw batch moved/tagged under `<schema>_quarantine`, with the verdict id | QUARANTINE |
| audit log | append-only JSONL, each record BLAKE3-chained to the previous one; `dcert ack` and `dcert revoke` are records too | always |
Product rules: the raw batch is never mutated; default policy on first install is **shadow mode** (`repair = off`: verdicts and reports
only); auto-apply must be switched on per table. A repair that depends on an earlier repair records that dependency (revocation re-checks).

## 3. Integration and architecture
**Order of delivery:** CLI -> dbt -> GitHub Action -> Airflow/Dagster.
- `dcert check --ref R --new N [--key k] [--queries q/*.sql] [--history dir]`, `dcert apply`, `dcert ack`, `dcert report`, `dcert bench`.
- **dbt**: an `on-run-start` / pre-hook `run-operation` wrapper or a thin dbt package that shells out to the CLI and points models at the
  repaired view [NV: exact dbt hook mechanics to be checked against current dbt docs]. Registered queries come from compiled model SQL.
- **GitHub Action**: runs `dcert check` on a sample snapshot in CI, posts `report.md` as a PR comment, fails on QUARANTINE.
- **Airflow / Dagster**: a small Python operator / asset check that calls the binary and branches on the exit code [NV: API details].
- **Execution engine**: DuckDB through `duckdb-rs` (joins, replay queries, Postgres/CSV/Parquet readers, out-of-core) with Arrow result
  batches; `arrow` / `parquet` crates for kernels and footers [NV: crate feature coverage for DECIMAL128 paths and Arrow export to be
  confirmed in M0].

**Rust workspace** (refines FABLE_DESIGN 2.6):
| crate | role |
|---|---|
| `dc-core` | `Transform` enum (compose / invert / loss bound / to-SQL), `Hypothesis`, `VersionSpace`, `Certificate`, `Verdict`; serde; BLAKE3 digests |
| `dc-io` | DuckDB session, source adapters (Parquet/CSV/DuckDB/Postgres), key discovery, key validity, witness join -> paired Arrow batches |
| `dc-sketch` | Arrow kernels: exact decimal/i128 sums, quantum detection, quantile grid, point masses, top-k, column digests, footer prefilter |
| `dc-propose` | closed-form fitters, rename/swap matching, `Proposer` trait + JSON adapter for external explainers |
| `dc-certify` | conflict counting, coverage, uniqueness modulo `Q`, mutation envelope, mixed-regime check; tiers A / C / B |
| `dc-replay` | parse and register `Q`, build the repair view, run reference vs repaired, exact comparison |
| `dc-report` | JSON, Markdown, self-contained HTML (template only, no JS framework), audit log |
| `dc-cli` | the `dcert` binary |
| `dc-bench` | drift injector (taxonomy + out-of-algebra), episode harness, metrics |

**Key data structures** (shape only):
- `Transform = Identity | Affine{c,b,round} | YearOffset(i32) | SecondsOffset(i64) | EpochUnit{from,to} | Recode(map) | Sentinel{value} | DayMonthSwap`
- `Hypothesis { matching: Vec<(ref_col, Option<new_col>)>, transforms: Map<ref_col, Transform> }`
- `Evidence { tier, m, conflicts, coverage flags, rho_plus, sample pairs, digests }`
- `Certificate { hypothesis, evidence, clauses: [bool; 5], q_results_digest, config_hash, prev_record_hash }`
- `Verdict { batch: Pass | Repair | Quarantine, columns: Map<col, ColumnVerdict>, surviving: Vec<Hypothesis> }`

**What stays Python:** the baselines (GE / dbt / Soda / pandera from `e0/`, Explain-Da-V, the LLM baseline), plotting, and the thin
dbt/Airflow/Dagster wrappers (their ecosystems are Python; the wrappers only call the binary). No Python inside the engine. A `pyo3`
binding is out of MVP scope.

## 4. MVP: milestones for ~3 weeks with agents
Every milestone: protocol/prereg before any run; CPU jobs under `flock ~/research/cpucompute.lock`, nice 15, <= 4 processes; the GPU is
not needed. Day counts are estimates.
| M | days | build | demo | acceptance test |
|---|---|---|---|---|
| **M0** skeleton | 1-2 | workspace, `dc-core`, `dc-io`, JSON verdict schema; E0 generator extended with a real overlap window; datasets snapshotted by the evidence agent | `dcert check` on a table against itself | self-pair -> PASS on every column; verdict validates against the schema; a reused-surrogate key (E0 seed 11 vs 12) is rejected by the key validity test; `cargo test` green |
| **M1** E0 end-to-end | 3-6 | `dc-propose`, tier A in `dc-certify`, `dc-replay`, `repair.sql` | the section-1 table, live, on the E0 retail feed | all 12 scenarios (D0-D9, H1, H2) x 5 seeds get the intended decision; **0 wrong repairs**; for every REPAIR the registered revenue report on the repaired view equals the clean report exactly; D9 quarantined with the 0.93 diagnosis; H1/H2 PASS |
| **M2** real data | 7-11 | mutation envelope, coverage clauses hardened, tiers C and B, mixed-regime check, `dc-bench` injector | OpenFoodFacts snapshot pair (witness tier, crowd edits = real revisions) and NYC TLC month pairs (no key: tiers C/B) | the E1 thresholds of section 5 (prereg); additionally the year-to-year TLC schema changes [NV: which exist] are reported as real positives, separately, never pooled |
| **M3** product surface | 12-14 | `dc-report` HTML/Markdown, quarantine table, audit log, shadow mode, dbt hook, GitHub Action | the `e0/dbt_proj` project with the gate in front; a PR that introduces D2 gets a report comment | dbt run: D2 -> models read the repaired view and the report number is right; D9 -> run stops with a readable report; audit chain verifies; a person who has not seen the tool can state from the report alone what changed (checked by an independent agent on 6 reports, >= 5 correct) |
| **M4** scale | 15-17 | out-of-core witness join, streaming kernels, footer prefilter | 10M rows x ~20 columns, Parquet, laptop | target: full check < 120 s and peak RSS < 4 GB at 4 threads (targets; if missed, report the real numbers and the bottleneck); results identical to the in-memory path on a 1M subset; timing only when the machine is otherwise idle, else labelled indicative |
| **M5** head-to-head + freeze | 18-21 | baselines wired into `dc-bench`; results tables | one command reproduces every table from public data | section 5 full comparison done; independent audit of the numbers; tagged release; draft of the system paper's evaluation section |
Cut line if time runs short: tier B, Postgres adapter, Airflow/Dagster wrappers and `materialize` mode go after the MVP. Tier A, the
contract, the report and the dbt hook are the product.

## 5. Proof that it solves the problem
### 5.1 Comparison set
1. **E0 suites** (GE-S1/S3, dbt-S1/S3, Soda-S1/S3, pandera-S2a, GE-S2b), unchanged from `e0/`: detection-only, two-valued.
2. **Naive explainer**: an Explain-Da-V-style paired regression / value-map fit whose top explanation is **auto-applied** whenever its fit
   error is under a fixed threshold. Run with Explain-Da-V's own code if it installs [NV]; otherwise our re-implementation, labelled as
   such. This is the baseline that decides whether the safety contract earns its keep.
3. **`dcert` ablations**: without the mutation envelope, without coverage clauses, without uniqueness-modulo-`Q`, without replay.
4. **LLM-repair baseline**, only if cheap: schema + 20 old/new sample rows -> proposed SQL transform, auto-applied; small local model when
   the GPU is free, otherwise skipped and stated as skipped. Also run as a `Proposer` feeding `dcert` (shows the certifier is proposer-agnostic).
5. AegisFlow (2610.06971): reported numbers as context only (private data, 3% wrong unit conversions); never a run baseline.

### 5.2 Episodes and metrics
Episodes = (feed, consecutive pair). Null = the real pair untouched. Positive = one injected transform by taxonomy, plus out-of-algebra
families (`x^1.1`, per-group scale, row-dependent tax), plus mixed-regime. Truth for "wrong" = a registered query result differs from the
clean result by more than the analytic rounding bound.
| metric | definition |
|---|---|
| silent-corruption rate | PASS (or pass-through) while a registered aggregate is wrong by > 1% (E0's definition) |
| **wrong-repair rate** | a repair was applied and it is not `Q`-equivalent to the truth; reported with an exact one-sided binomial upper bound |
| false quarantine | QUARANTINE (or an alert, for baselines) on a null episode / null column |
| coverage | share of in-algebra positives repaired correctly |
| diagnosis recall, set size | truth is in the emitted hypothesis set; median size of that set |
| analyst-time proxy | items a human must open per episode (alerts or quarantined columns), and the share that arrive with a correct one-line diagnosis. A proxy; no human study is claimed |
| applicability | share of columns with witnesses or an invariant |
| runtime, peak RSS | per pair, 1 and 4 threads |

### 5.3 First evaluation E1 (CPU, <= 2 h, pre-registered before any run; data fixed in the prereg)
Data: E0 retail feed with overlap (12 scenarios x 5 seeds) + one OpenFoodFacts pair ~30 days apart (numeric nutrient columns + 3
categorical, key = `code`), 9 injected families x columns x 5 seeds, 2 out-of-algebra families, registered `Q` = 3 group-by sums.
| id | threshold | consequence |
|---|---|---|
| KILL-1 | any REPAIR on a null column that a blind adjudicator cannot tie to a documented upstream change | contract clauses (i)-(iii) are wrong as written |
| KILL-2 | any in-algebra positive repaired with a non-`Q`-equivalent transform (wrong repair > 0) | same |
| KILL-3 | false quarantine on real null columns > 25% | tool is too noisy to ship; downgrade to "immutable-fact feeds only" |
| KILL-4 | out-of-algebra positives REPAIRED in > 1% of cases | certificate unsafe |
| KILL-5 (vacuity) | the naive explainer has 0 wrong repairs **and** coverage within 5 points of `dcert` | the safety contract adds nothing; keep the tool, drop the mechanism claim |
| KILL-6 | silent-corruption rate of `dcert` on witness-bearing in-algebra positives > 0, or not lower than the best E0 suite overall | no product advantage |
| PASS-1 | coverage >= 70% of in-algebra positives repaired and correct | |
| PASS-2 | E0 decision table 60/60 (12 x 5) as intended | |
| PASS-3 | >= 30 OFF columns with `m >= 299` witnesses (so 0 errors supports a <= 1% bound at 95% per column, under exchangeability) | else the result is "underpowered", not "pass" |
| PASS-4 | false quarantine <= 10% (target; between 10% and 25% = "works, noisy") | |
| controls | self-pair -> all PASS; the unpaired QQ fit must fail to separate x0.93 from real change (else the benchmark is too easy) | instrument invalid if violated |
Reported whichever way it goes. Column-level results are not a batch-level guarantee: the episode-level bound needs many independent
batch pairs and is a later experiment.

## 6. Differentiation (honest)
Product capabilities of commercial tools are from memory and marked [NV]; they must be checked against current docs before any public claim.
| tool | what it does well | what it does not do | `dcert` relation |
|---|---|---|---|
| GE / Soda / dbt tests / pandera (E0-measured) | declared expectations; catch structural and large-range breaks | no "what changed"; typical suites silent on 6/9 drifts; careful suites false-alarm on real change; no repair | complementary: `dcert` runs before them and can emit a result in their format |
| Observability (Monte Carlo, Bigeye, Anomalo...) [NV] | learned anomaly monitors on volume/freshness/distribution, lineage, incident workflow | anomaly != diagnosis; same drift-vs-real confound; no certified repair [NV] | we are a narrow gate, not a platform; no lineage, no incident management |
| Fivetran / Airbyte schema handling [NV] | propagate structural changes (add/drop/type) to the destination | value semantics (unit, calendar, recode) untouched; a rename typically arrives as drop + add [NV] | `dcert` covers the value-level and rename-as-identity cases they pass through |
| Datafold-style data diff (vendor page fetched) | value-level comparison of two tables | reports differences; does not infer the transform or decide | we use the same pairing idea and add inference + decision |
| Affidavit (EDBT 2020), Explain-Da-V (2301.13095) | **the hypothesis layer**: induce value transforms between versions | return the simplest/top-ranked explanation; no refusal, no natural-mutation model, no downstream replay, no wrong-repair rate; evaluated on constructed changes | we reuse the idea and add the certification layer; they are our main baseline |
| AegisFlow (2610.06971) | closest *system*: LLM-written code patches with shadow replay; reports 92% patch success, 3% wrong unit conversions | private data, no acceptance condition, no refusal contract, not reproducible | closed transform class, deterministic contract, public benchmark; much narrower scope (no code patching, no scraping fixes) |
| Valentine (ICDE 2021) | unpaired schema matching by similarity | no value transform, no abstention rule | possible `Proposer` for renames when there are no witnesses |
| AVH (KDD 2023) | history-calibrated alerts with precision guarantees | alerts, not attribution or repair; internal data | we use history only for `rho+` |
Where `dcert` is worse: it needs witnesses or invariants for its strong claims; its algebra is hand-written; it knows nothing about
freshness, volume, lineage or contracts; it does not fix pipeline code; and "safe" means "safe for the registered queries", so an
unregistered consumer is protected only by the strict default (`Q` = all columns).

## 7. Paper and thesis split; venues
**Our paper (system/tool paper).** Framing from the novelty audit: *from explaining to certifying: when is it safe to auto-apply an
inferred value transformation between dataset versions?* Claims: the safety contract (uniqueness modulo registered queries, refusal with
the surviving set), the history-calibrated mutation envelope, a measured wrong-repair rate with its bound and the out-of-algebra residual,
a public benchmark whose hard negatives are real revisions, and the open-source Rust system. Not claimed: the transform fit, detection,
conformal/binomial statistics, "first to measure wrong fixes", the consumer-relative quotient as an original idea.
**Friend's thesis (independent of our engine internals).** Options: (a) integration layer and case study (dbt / Airflow gate, shadow-mode
deployment on a public pipeline); (b) E0 extended to real feeds (the G7 measurement); (c) drift taxonomy + injector; (d) report usability
study. Needs only the CLI and `verdict.json`. Open coordination point: the friend's earlier "ReplayGuard" may overlap clause (v)
(query replay); the owner should ask before the split is fixed. No agent contacts the friend.
**Shared artifact:** the benchmark, built only from public data.
**Venues (journal-first; every fact below is [NV]: scope, quartile, fees and tool-paper tracks must be verified before choosing).**
| venue | fit | note [NV] |
|---|---|---|
| Information Systems (Elsevier) | data management systems + evaluation | subscription route may be free of charge |
| ACM Journal of Data and Information Quality (JDIQ) | closest topical fit (data quality) | quartile and fee status unknown |
| Data & Knowledge Engineering (Elsevier) | applied data engineering | |
| The VLDB Journal | only if the benchmark and real-positive set turn out strong | high bar; audit puts the mechanism-only paper below it |
| SoftwareX / Journal of Open Source Software | short software paper alongside the main one | SoftwareX may charge an APC; JOSS is believed free and is not a research-results venue |
| arXiv | first, always | |
| Demo tracks (VLDB / SIGMOD / EDBT / ICDE) | natural for a tool | conferences are unfunded: only with a travel grant |

## 8. Risks and kill criteria for the product
| # | risk | how we find out | kill / downgrade rule |
|---|---|---|---|
| P1 | **Refuses almost everything on real data** (crowd edits, restatements push columns over `rho+`) | M2 false quarantine on null columns | > 25%: restrict the product claim to immutable-fact feeds; > 50%: the gate is unusable as a default, ship as an explainer + report only |
| P2 | **Safety contract is vacuous** (naive auto-apply is just as safe) | KILL-5, ablations | drop the mechanism claim; paper becomes benchmark + system description |
| P3 | **Witnesses are rare in real pipelines** (append-only facts) | applicability metric on TLC + OFF; G1 stays unmeasured for industry | applicability < 30% of columns for tiers A + C: position as a gate for snapshot/dimension/re-delivered feeds only, and say so on the first page |
| P4 | **Wrong repair ships** | KILL-1/2/4; shadow mode in the field | any wrong repair in E1 = stop auto-apply by default until the clause is fixed and re-tested on fresh seeds |
| P5 | **Registered queries are not available** in practice, so the strict default quarantines every ambiguity | M3 dbt integration: can `Q` be extracted from compiled models automatically? | if not automatic, uniqueness-modulo-`Q` is a paper idea, not a product feature |
| P6 | **Mixed-regime drift** passes the witness tier silently | dedicated benchmark family | if the within-batch check misses > 10% of them, the claim weakens from "safe gate" to "safe when it repairs" |
| P7 | **Out-of-algebra drift** dominates real life | leave-one-family-out; real positives from release notes | no statistical remedy exists; report it, widen the algebra only with a new prereg |
| P8 | Prior art closer than found (search-level audit; data-exchange theory unread in detail) | second audit before submission | rewrite claims; the tool is unaffected |
| P9 | Engineering: DuckDB/Arrow DECIMAL paths, float replay noise, 10M-row memory | M0 spike, M4 | fall back to scan-based exact sums on the certification sample only |
| P10 | Scope creep into an observability platform | review at each milestone | anything outside detect -> hypothesise -> certify -> decide -> report is refused for the MVP |

**Bottom line.** The product is a narrow, checkable thing: a certifying gate on top of known explainers. It is worth shipping if, on real
version pairs, it repairs most in-algebra drift with zero observed wrong repairs, keeps false quarantine low enough to live with, and
beats a naive explainer on safety. If the naive explainer is equally safe, we still have a useful open-source tool and a benchmark,
but not a mechanism paper.
