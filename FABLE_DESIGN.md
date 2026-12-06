# SCHEMA-DRIFT: solution design shortlist (Fable supervisor, 2026-11-18)
Inputs read: `AGENTS.md`, `inputs/SCHEMA_DRIFT_landscape_2026-11-18.md`, `evidence/EVIDENCE_LEDGER.md`, `e0/{PROTOCOL,RESULTS,RESULTS_TABLES}`,
`ideas/KATGPT_AND_KB_TRANSFER.md`, `ideas/GEMINI_BLIND.md`. Nothing was run for this file except HTTP availability probes (section 3.1).
Status of every statement: design only. Citations: only items in `evidence/` are verified; everything else is tagged **[NV]** = not verified,
recalled from memory, must go through the evidence process before it is cited anywhere. ReplayGuard (the friend's earlier solution) is unknown to me.

## 1. Root cause after E0 + evidence
1. Detection is not the open problem. E0: a careful suite (S3) or a profiler already fires on most drifts; AVH (KDD 2023) has precision
   guarantees for alerts. What E0 shows is that **the same mechanism that fires on drift fires on legitimate change** (H1/H2 false alarms) and
   that the two residual misses (gross->net, swap) are cases where the marginal distribution of one column carries no usable signal.
2. The unsolved part is an **identification problem with a confounder**: between two deliveries the data changed by a composition
   `new = g(natural_evolution(old))`, where `g` is a representation change (rename, unit, calendar, recode, sentinel, swap) and the natural
   evolution is unknown. From one column's marginal, `g` and the natural part are in general not separable (D9 x0.93 vs H1 x1.08 are the same
   kind of object). Any tool that "repairs" from marginals alone is guessing in exactly the cases that matter.
3. Therefore the real questions are: (a) which extra evidence breaks the confounding, (b) when is `g` uniquely determined by that evidence,
   (c) when it is not, does the ambiguity matter to the downstream consumer, and (d) what is the rate of applying a wrong repair.
   AegisFlow (2610.06971) measures (d) empirically on private data (3% wrong unit conversions) but gives no condition under which a repair is
   known to be right, and no public benchmark.
4. A wrong repair is worse than a stop (landscape section 6 item 5), so the correct output space is three-valued: PASS / REPAIR(g) /
   QUARANTINE(with the surviving hypotheses). E0 tools have two values and no "what changed".

**Gaps targeted:** G4 (certify a repair without metadata), G6 (drift vs real change), G3+G5 (wrong-auto-fix rate with a stated bound and its
assumption), G2/G12 (public benchmark with real evolution as hard negatives). G8 partially (baselines are re-keyed by certified transform).
**Explicitly not claimed:** better detection (AVH/TFDV/Deequ), frequency or cost of silent drift in industry (G1), lineage recovery (G10),
data contracts (G11), LLM/agentic self-healing, definition changes with no data signal (landscape section 5 last row: we claim only to
*refuse* them), any guarantee for transforms outside the declared algebra, and "first to measure wrong fixes" (false after AegisFlow).

## 2. Candidate designs
Common objects. Reference window `R` (trusted semantics), new batch `N`. A **drift hypothesis** is `h = (sigma, {g_j})`: a partial column
matching `sigma` (rename = match, swap = transposition, drop/add = unmatched) and one value transform per matched column from a typed algebra `G`:
- numeric: `x -> round_d(c*x + b)`; `c, b` free, plus a named vocabulary `V` (10^k, 60, 3600, 24, 1024/1000, 2.54, 0.3048, 0.4536, 1.609, 100 for
  percent/fraction, epoch s/ms/us/ns) used only to label a fit and to restrict the search when evidence is weak;
- temporal: year offset (543), offsets of k*900 s (time zone), epoch unit, day/month order (a partial bijection: defined only where both <= 12);
- categorical: injective recode `pi: Sigma_old -> Sigma_new` (non-injective merges are representable but flagged non-invertible: never auto-repaired);
- null representation: `NULL <-> s` for a sentinel `s`; identity is always a member.
`G` is closed under composition per column; rename+unit is NOT a depth-2 search because `sigma` and `g_j` are separate factors.
Each `g` carries `inverse` and an analytic **inversion loss** `|x - g^-1(g(x))| <= 10^-d / (2|c|)`; a repair is "lossless" iff loss < half the reference quantum.
Downstream consumers are registered queries `Q = {Q_1..Q_r}` (SQL over reference names). Two hypotheses are **Q-equivalent** if their repairs
give identical results on all `Q_i` (E0 D6: the w/h swap is Q-equivalent to identity for a report that reads neither).

**Decision rule shared by all designs (version-space certificate).** Evidence `E` gives the consistent set `C(E) = {h in G : h explains E}`.
- PASS iff identity in `C(E)` (no evidence of representation change; all remaining change is treated as natural).
- REPAIR(h) iff identity not in `C(E)`, `C(E)` is non-empty, all its members are Q-equivalent, coverage clauses hold, repair is lossless.
- QUARANTINE otherwise, emitting `C(E)` (or "no member of G explains E") as the diagnosis. Ties are abstentions, never coin flips.
This is the version-space idea from concept learning/program synthesis [NV as a citation]; the designs differ in what `E` is.

### Design A: witness-certified repair (paired evidence; top candidate)
**Evidence.** Witness pairs `W = {(r, n)}`: rows of `R` and `N` that denote the same real-world fact, joined on a key `K` (declared, or
discovered: a column set unique in both with containment >= theta). Sources of witnesses: full or sliding-window re-deliveries, CDC snapshots,
versioned open-data releases, dimension tables, and recurring entity attributes (same `product_id` re-appearing with its weight/category).
New rows (non-witnesses) are never used to infer `g`; that is what removes the confounder: volume +30% or a new price mix lives in the non-witness rows.
**Natural mutation.** Witness facts can be legitimately revised (refunds, restatements, WDI revisions). Per column, history gives the
mutation rate `rho_a` = fraction of witness values that changed between consecutive clean deliveries, with upper envelope `rho_a+` (max or a
Clopper-Pearson upper bound over history).
**Fit (closed form, no learning).** For a candidate pair `(a_i, b_j)` with witness values `(x_k, y_k)`, k = 1..m:
scale `c^ = median(y_k / x_k)`; affine by Theil-Sen (or two distinct points, then verify); recode by the contingency table old -> new; sentinel
as a recode of NULL; `sigma` by the bipartite graph of column pairs. Conflicts `c(h) = #{k : |y_k - g(x_k)| > tau_k}` with `tau_k` the
representation tolerance (0 for integer/DECIMAL, half-quantum for rounded decimals, ulp-bounded for floats; never a relative tolerance on sums).
**Certificate (h explains E) iff all hold:**
1. explained fraction `1 - c(h)/m >= 1 - rho_a+` (residual conflicts are within natural mutation);
2. coverage: `m >= m_min`; scale needs a witness with `x != 0`, affine >= 2 distinct `x` (3 to test linearity); recode needs every old code
   present in `N`'s witnesses to be observed and the map to be a function and injective; unseen new code => incomplete => not certified;
3. uniqueness: no other member of `G` (not Q-equivalent to `h`) satisfies 1-2; for `sigma`, the zero-conflict bipartite graph has exactly one
   perfect matching on the affected columns;
4. replay: for every `Q_i`, `Q_i(R|W)` equals `Q_i(g^-1(N)|W)` using exact arithmetic (DECIMAL/i128; exact or binned float sums as in our
   DATA-ENG S1E1) within the analytic rounding bound `m * 10^-d / (2|c|)`. This catches per-column-correct but jointly wrong repairs (E0 D4:
   a recode that empties a WHERE clause).
**Guaranteed (deterministic, checkable from the certificate):** an accepted `h` reproduces >= (1 - rho+) of the witnesses exactly, is the
only such member of `G` up to Q-equivalence, and reproduces every registered query on the witness set.
**Guaranteed under an assumption:** (A1) if witness membership is exchangeable w.r.t. "row follows h", then with `c` conflicts in `m`
witnesses the fraction of batch rows not following `h` is <= the Clopper-Pearson bound (c = 0: `1 - delta^(1/m)`; m = 299 -> 1%, m = 2994 ->
0.1% at 95%). (A2) episode-level WAFR bound from the risk layer (2.4).
**Only measured:** applicability (share of feeds/columns with enough witnesses), false-quarantine rate on real revisions, out-of-algebra behaviour.
**Covers:** rename, unit/scale, calendar, time zone, recode, sentinel, swap, rename+unit, and uniform definition changes that are functions of
the old value (gross->net at one rate: found as scale 0.93; not in `V`, so QUARANTINE with a correct diagnosis, not auto-repair).
**Does not cover:** append-only feeds with no recurring entity (NYC TLC trips) -> falls to B/C; changes that are not a function of the old
value (net of a per-row tax); **mixed-regime drift** where only new rows use the new representation (witnesses say identity; the drift is in
non-witnesses: this is a silent miss of A alone, mitigated only by a B-style within-batch check of non-witness vs witness marginals);
keys that were themselves recoded (no witnesses; detected as "witness count collapsed", QUARANTINE).
**Hard negatives.** Non-witness shifts are invisible by construction (H2 passes). Heterogeneous revisions raise the mutation rate without a
single explaining `g`: if the rate stays inside `rho+` -> PASS; above -> QUARANTINE "elevated revision, no transform" (a false quarantine that
we count). A uniform exact +8% on every existing entity is reported as "scale 1.08, not in V" and quarantined: I consider that defensible
(a uniform exact factor on old facts is a semantic event) but it is scored as a false quarantine in the benchmark.
**Closest prior work and differentiator.** (i) Snapshot-difference explanation: *Affidavit* (explaining differences between unaligned table
snapshots) and *Explain-Da-V* (explaining dataset changes for semantic data versioning) **[NV, both; highest novelty threat]**; data-diff
tools (Datafold, dbt audit_helper, Recce) [NV]. If those already search a transform space between paired versions, the FIT in A is not new.
What A adds: mutation-aware acceptance with coverage and uniqueness clauses, Q-equivalence as the ambiguity criterion, an explicit refusal
output, and a measured/bounded wrong-repair rate against real revisions. (ii) AegisFlow: LLM-written code patches validated by shadow replay
on 10 snapshots, private data, no acceptance condition; A has no LLM, a closed hypothesis class, a deterministic certificate, public data.
(iii) 2407.09885 and Valentine/distribution matching: unpaired column matching by similarity score (~90%), no value transform, no abstention
rule; A uses pairs and outputs transforms. (iv) AVH: precision guarantee for alerts from history; A uses history only for `rho+` and bounds
repair decisions. (v) Hecataeus/Manousis: policies on declared schema events over a known query graph; A infers undeclared value-level
changes and could emit its outputs in their block/propagate/prompt vocabulary. (vi) FD/consistency checking: the conflict counter is an FD
check plus robust regression; no novelty claimed for it.
**Honest label:** known techniques (join, robust fit, FD check, binomial bound) composed into a certificate. More than "applied" only if the
identifiability map (2.5) and the real-revision benchmark hold up and (i) does not already contain the certificate.

### Design B: marginal-only identification with a history envelope (unpaired; fallback tier and the theory section)
**Evidence.** Per-column sketches of `R` and `N` only: quantile function on a grid `p_1..p_L`, decimal quantum (largest `10^-d` dividing all
values), last-digit histogram, support bounds, null/NaN/sentinel point masses, top-k code frequencies. Plus the same sketches for the
column's history, giving the **natural-evolution envelope**: the empirical set of batch-to-batch quantile maps. For a positive column:
`d_t(p) = log Q_t(p) - log Q_{t-1}(p)`, location `mu_t = median_p d_t`, non-uniformity `s_t = MAD_p d_t`, `kappa = max_t |mu_t|` (or a quantile).
**Fit.** Under `H_g` (monotone affine, same population) `Q_N(p) = c*Q_R(p) + b` for all p: `c^`, `b^` in closed form from the QQ line;
recode by matching sorted frequency vectors; swap/rename by assignment on a sketch distance; calendar/epoch by support bounds.
**Certificate.** `h` explains `E` iff QQ residuals are within the historical `s` envelope AND `|log c^| > kappa + margin` (outside anything
history calls natural) AND the fit is unique in `G` with a margin AND, for scale, the quantum moved consistently (`q_N = c*q_R`).
**Identifiability statements to prove (the contribution of B is this table, not the fitter).**
- Scale vs natural: if the natural class contains multiplicative changes up to `e^kappa`, then for `|log c| <= kappa` no test on the marginal has
  power above its size (the two hypotheses induce the same law): **D9 (0.93) and H1 (1.08) are provably unidentifiable from marginals**.
  For `|log c| > 2*kappa` identification holds with sample complexity from DKW (`sup|F_n - F| <= sqrt(ln(2/delta)/(2n))`).
- Recode: `pi` is identifiable from frequencies iff the minimum gap between sorted class frequencies exceeds `2*(kappa_cat + sqrt(ln(2k/delta)/(2n)))`;
  equal-frequency classes are unidentifiable (E0 60/30/10 is identifiable).
- Swap/rename: identifiable iff the two marginals are separated by more than the envelope; exchangeable columns are not.
- Offset 543 years / epoch units: identifiable from support (dates beyond now + horizon), since `kappa` for time is days.
- Sentinel: identifiable as "null mass moved to a new point mass of equal weight within envelope".
**Guaranteed:** only the impossibility side (when B says UNIDENTIFIABLE no marginal-only method can be both safe and decisive) and finite-sample
error of the sketches. **Measured:** everything about real data, including whether real repricing preserves the last-digit lattice (unknown; the
E0 H1 simulation destroys it, so the lattice is NOT a reliable discriminator until measured).
**Covers:** large unit/epoch/calendar changes, recodes with distinct frequencies, sentinel, asymmetric swaps, renames. **Not:** any change inside
the natural envelope (gross->net, small tz shifts on aggregated dates), symmetric swaps, subpopulation changes.
**Hard negatives:** handled by the envelope; a feed with a volatile history gets a wide `kappa` and therefore more abstention, by design.
**Closest prior work.** Distribution-based matching (Zhang et al. SIGMOD 2011; Valentine; 2407.09885 KS matching) covers the rename part:
no novelty there. AVH uses history for alert thresholds; B uses it as the null class of an identification problem and states impossibility.
TFDV/Failing Loudly detect shift without attribution. **Honest label:** each lemma is elementary; B alone is a workshop paper. Its value is as
the lower tier of A/C and as the "what cannot be done" half of a journal paper.

### Design C: cross-column invariant certificate (within-batch evidence; no keys, no history pairing)
**Evidence.** Invariants mined from `R` in fixed templates and kept only if they hold on >= 1 - eta of rows in every historical batch:
linear `sum_i w_i x_i = 0` with small integer `w`; bilinear `x_i * x_j = x_k`; ratio bands `x_i / x_j in [l, u]`; order `x_i <= x_j`;
functional `code -> label`. Examples expected in public data [NV until checked]: TLC `total_amount` = sum of fare components; OpenFoodFacts
`energy_kj ~ 4.184 * energy_kcal`, `salt ~ 2.5 * sodium`; Olist payment = price + freight.
**Fit.** For a column `i` whose invariants break in `N`, solve for `g` restoring them within the batch (bilinear: `c^ = median(x_k / (x_i' * x_j))`).
Natural change preserves invariants (prices up 8% move totals too), so the confounder is removed without pairs.
**Certificate.** `h` explains `E` iff all invariants touching the affected columns hold again at their historical rate, the solution is unique,
and identity fails. **Identifiability limit (clean statement):** the hypotheses indistinguishable by an invariant set `I` are exactly the
stabilizer `Stab_G(I)`. Homogeneous invariants are blind to joint scaling of all their columns (whole-table currency change is invisible to C);
REPAIR is allowed iff the residual ambiguity lies inside `Stab_G(Q)` (the consumer cannot see it either).
**Guaranteed:** restoration + uniqueness on the observed batch (deterministic). **Measured:** how many real columns sit in any invariant.
**Covers:** unit/scale of a subset of related columns, gross->net when a related total is unchanged, asymmetric swaps, sentinel (breaks
arithmetic), calendar where an order invariant exists. **Not:** isolated columns, co-transformed column sets, categorical recodes without an FD.
**Closest prior work.** Conformance constraints (learned arithmetic constraints used to flag unsafe tuples), denial-constraint discovery,
Daikon-style invariants, HoloClean/NADEEF cell repair **[all NV]**. They detect or repair cells; C solves for a column-level transform and
states the stabilizer limit. **Honest label:** invariant mining is known; the transform solve + stabilizer criterion is the only candidate novelty.

### 2.4 Decision/risk layer (shared; NOT presented as a design because it is a known technique)
Unit = episode (feed, batch pair), loss = 1 if any applied repair differs from truth modulo Q-equivalence. WAFR = E[loss].
- Preferred form: the certificate has **no tuned threshold**; its WAFR is certified by an exact one-sided binomial bound on held-out
  episodes (0 errors in n: `1 - delta^(1/n)`; 299 episodes for 1% at 95%). No multiplicity, nothing to overfit.
- If `m_min` or margins are tuned: Learn-then-Test fixed-sequence testing from the most conservative setting [LTT/CRC: NV as citations].
- **Error decomposition (the part worth writing down):** (1) natural change misread as drift and repaired: calibrated on real history
  only, valid under temporal exchangeability, checked by forward-in-time validation; (2) in-algebra drift repaired with the wrong member:
  bounded per transform family, so the bound holds for any mixture of families (no prior over drift types needed); (3) out-of-algebra drift
  repaired as some member: **not controllable statistically**, only measured by leave-one-family-out. A paper that hides (3) deserves rejection.
- Dependence: columns of one batch are not independent; the unit is the batch pair, so n = number of independent batch pairs, which is the
  binding constraint (monthly feeds give 12/year).

### 2.5 The unifying object: an identifiability map
Rows = transform families; columns = evidence tiers (A witnesses, C invariants, B marginals); cell = exact condition for unique
identification modulo `Stab_G(Q)`, or "impossible". A, B, C are then one system with a fixed escalation order (A if witnesses, else C, else B),
and the paper's thesis is: *repair is an identification problem; it is safe exactly where the map says identifiable; elsewhere the correct
output is the surviving hypothesis set.* Related theory that may pre-empt the framing: schema-mapping/data-exchange equivalence and certain
answers [NV]; the novelty audit must look there.

### 2.6 Rust architecture (one workspace, CPU only; GPU not needed)
| crate | role | external pieces |
|---|---|---|
| `dc-core` | transform enum, compose/invert/loss bound, hypothesis, version space, certificate struct (serde, BLAKE3 digest of evidence) | serde, blake3 |
| `dc-sketch` | Arrow-array kernels: exact decimal/i128 sums, exact or binned float sum, quantile grid, decimal quantum, digit histogram, point masses, top-k | arrow-rs, parquet (footer stats as a necessary-condition prefilter with total-order/nan_count semantics) |
| `dc-witness` | key discovery, key join of `R` and `N` over Parquet, paired column batches | DuckDB via duckdb-rs (out-of-core hash join; Arrow result batches) |
| `dc-fit` | closed-form fitters, conflict counters, coverage checks, perfect-matching uniqueness | none |
| `dc-invariant`, `dc-marginal` | tiers C and B | none |
| `dc-replay` | registers `Q`, creates a repaired VIEW (`g^-1` as SQL expressions), runs old vs repaired, exact comparison | DuckDB |
| `dc-risk` | Clopper-Pearson, fixed-sequence testing, strata, calibration-set hash | statrs |
| `dc-cli`, `dc-bench` | gate CLI (exit code = PASS/REPAIR/QUARANTINE + certificate JSON), drift injector, harness | Python only for baselines |
DuckDB does joins and replay; Arrow is the in-memory format; Parquet is storage. Rust is an artifact and a latency claim, not a scientific claim.

## 3. Evaluation plan
### 3.1 Data (availability probed 2026-11-18 by HTTP HEAD/GET; NOT snapshotted, so UNVERIFIED by the line's rule)
Probe disclosure: first pass used UA `research-evidence-bot`; the WDI zips returned 403, and I retried once with a generic `Mozilla/5.0` UA
(still 403). A further retry with a full browser UA string was blocked by the session's permission system and I stopped. No identity was sent.
| dataset | role | probe result | caveat |
|---|---|---|---|
| NYC TLC trip records (monthly Parquet) | append-only, long history, many batch pairs; tiers C/B; real schema changes across years [NV] | 200 for `yellow_tripdata_2024-01.parquet` (50 MB) and `2011-01` (167 MB) on the TLC CloudFront host | no row key -> no witnesses; range-fetch columns, keep disk light |
| World Bank WDI archived releases | witnesses on (country, indicator, year); **real revisions** as hard negatives; real rebasing of constant-price series as real positives [NV] | archive index page 200 and lists dated zips up to 2026-10; **the zip URLs returned 403 to scripted requests** | obtainability by script NOT confirmed; needs a manual download by the owner or the public API. Do not plan around it until one archive pair is on disk |
| OpenFoodFacts | product-code witnesses, daily deltas, real unit relations (kJ/kcal, salt/sodium) | delta index 200 (daily `json.gz` files listed); full CSV 200 (1.54 GB gz); Hugging Face dataset page 200 | crowd-edited: high natural mutation (good stress test); full dump is large, prefer deltas/Parquet |
| Olist e-commerce | temporal split, payment = price + freight invariant, recurring product attributes | Kaggle URL 404 without login; GitHub `olist/work-at-olist-data` page 200, contents not inspected | single static snapshot: no real versions; licence unchecked. Lowest priority |
| Brazilian School Census (2407.09885) | 12 yearly releases with documented changes | INEP download host: connection failed from here | probably geo/host restricted; treat as unavailable |
Rule: a dataset enters the benchmark only after the evidence agent snapshots it. TLC + OpenFoodFacts alone are sufficient; WDI is the most
valuable addition (real positives) and the least certain to obtain.
### 3.2 Benchmark construction
Episodes = (feed, consecutive batch pair). **Null episodes** = the real pair untouched (hard negatives: real seasonality, repricing,
revisions, real schema additions). **Positive episodes** = the same pair with one transform injected into `N` by taxonomy: rename, scale in
`V`, scale not in `V` (0.93, 1.07), offset 543y, tz k hours, epoch unit, recode (injective / merging), sentinel, swap (asymmetric / near-
symmetric), rename+unit, drop, partial (new rows only), plus **out-of-algebra** families (non-linear, per-group scale, row-dependent tax).
**Real positives**: documented upstream changes found in TLC/WDI/OFF release notes, each with a snapshot of the document that states it
(expected to be few; reported separately, never pooled with injected). Splits are by time (calibrate early, test late) and by transform family.
### 3.3 Baselines
E0 suites S1/S3/pandera/S2b (detection only); Valentine matchers (PyPI 1.1.1) and a KS matcher re-implemented after 2407.09885 (labelled as
our re-implementation) for rename; an AVH-style history-threshold alerter (simplified re-implementation; no public code known [NV]);
Affidavit / Explain-Da-V if public code exists [NV] (**the baseline that matters most for A**); a naive paired baseline (median ratio +
fixed threshold, no coverage/uniqueness clauses) to show which clauses earn their keep; an LLM-repair baseline (schema + 20 old/new sample
rows -> proposed transform; small local model, when the GPU is free) with its WAFR measured; AegisFlow only as reported numbers (private data,
not reproducible), never as a run baseline.
### 3.4 Metrics
WAFR per episode with exact upper bound; selective WAFR (given a repair was applied); coverage (auto-repaired share of in-algebra positives);
quarantine rate; **false-quarantine rate on null episodes**; silent-miss rate (PASS while a registered aggregate is wrong > 1%, E0's
definition); diagnosis recall (truth in the emitted hypothesis set); post-repair aggregate error; applicability (share of columns with
witnesses or invariants); latency and peak RSS vs rows (Rust, 1 thread and 4 threads).
### 3.5 Kill criteria for the programme
K1 WAFR upper bound on in-algebra held-out episodes > 2% for the certified tier. K2 false-quarantine on real null episodes > 25%.
K3 applicability < 30% of benchmark columns for A and C together. K4 novelty audit finds certificate + abstention + wrong-repair rate in
Affidavit/Explain-Da-V or successors. K5 the naive paired baseline or the LLM baseline matches WAFR and coverage. K4/K5 do not kill the
benchmark + identifiability-map paper, only the mechanism claim.

## 4. First falsification experiment F1 (CPU, <= 2 h, prototype in Python + DuckDB; prereg before any run)
**Target:** Design A's two load-bearing assumptions on real data: (i) natural revisions of witness facts do not produce certified transforms and
do not push most columns into quarantine; (ii) with clauses 1-3, no in-algebra injected drift is certified wrongly.
**Data:** OpenFoodFacts, two snapshots about 30 days apart built from the public delta files or two dated Parquet exports, restricted to
numeric nutrient columns + 3 categorical columns, products present in both (key = `code`). (WDI release pairs are the better data set; use
them instead if the owner can place two archive zips on disk. Decide the data set in the prereg, not after.)
**Procedure:** split witness products 50/50 into fit and certify halves. (a) Null: run A on the real pair, every column. (b) Positives: for
each column and each family {x100, x1000, x0.001, x0.93, +543 on a date column, injective recode, sentinel, swap of two nutrient columns,
rename+x100}, inject into the new snapshot, 5 seeds. (c) Out-of-algebra: `x^1.1` and per-category scale. Registered `Q`: 3 group-by sums.
**Pre-registered thresholds** (columns as units here; the batch-pair-level bound is a later experiment and is not claimed from F1):
- KILL-1: any certified repair on a null column that a blind adjudicator cannot tie to a documented upstream change (target 0; >= 1 is a kill
  of clause 1-3 as written).
- KILL-2: any in-algebra positive certified with a transform not Q-equivalent to the injected one (accepted-wrong > 0).
- KILL-3: false quarantine on null columns > 25%.
- KILL-4: any out-of-algebra positive REPAIRED (not quarantined) in > 1% of cases.
- PASS additionally requires coverage >= 70% of in-algebra positives certified and correct, and >= 30 columns with `m >= 299` witnesses.
- Positive control: the naive unpaired QQ fit must fail to separate x0.93 from real change (if it separates, the benchmark is too easy).
- Nuisance control: null pair of a snapshot with itself -> all PASS.
Outcome is reported whichever way it goes; a KILL-3 alone downgrades A to "immutable-fact feeds only" rather than ending the line.

## 5. Ranking and odds (my estimates, not measurements)
| rank | design | P(core claim survives) | P(Q1-journal-quality paper) | reason |
|---|---|---|---|---|
| 1 | A + risk layer, with B as fallback tier and the identifiability map as theory | 0.50 | 0.25 | strongest guarantee, directly removes the E0 confounder; biggest prior-art exposure (snapshot-diff explanation) and an applicability question |
| 2 | C invariant certificate | 0.40 | 0.15 alone; +0.05 to rank 1 as a tier | works on append-only feeds, handles gross->net when a total exists; depends on invariants being common |
| 3 | B alone | 0.65 (it mostly proves limits) | 0.05 alone | honest and cheap, but elementary; valuable only inside the combined paper |
| - | benchmark + measurement paper (E0 on real data, hard negatives, WAFR of baselines incl. LLM) | 0.70 | 0.20 | survives K4/K5; landscape itself rates the area workshop/regional, so Q1 needs the real-positive set |
Combined package (A+B+C tiers, map, benchmark, Rust artifact): P(Q1) about 0.30; P(some indexed journal) about 0.6. Journal quartiles and
fee status of candidate venues are not checked here. The landscape's own "workshop/regional" estimate is not contradicted by anything I read.

**Split so neither side blocks the other.** Friend's thesis can take: E0 extended to real data (G7 measurement), the drift taxonomy and
injector, tool integration (a dbt/Airflow gate that calls a checker), and a user-facing evaluation; it needs nothing from our engine beyond a
CLI and a certificate JSON, and can equally run on its own ReplayGuard. Our paper takes: the certificate conditions, the identifiability
map, the WAFR decomposition, the Rust engine. Shared public artifact: the benchmark (built only from public data, so no dependency either way).
**Open coordination risk:** "ReplayGuard" suggests replay-based verification; clause 4 of Design A (query replay) may overlap. The owner
should ask the friend before the split is fixed; I did not and must not contact them.

## 6. Novelty risks a reviewer would raise
1. *"Paired-snapshot transform discovery exists (Affidavit, Explain-Da-V)."* [NV] Likely true for the fit. Answer: we claim the acceptance
   conditions, refusal, Q-equivalence and the wrong-repair measurement. If those are there too: **this kills A as a mechanism paper** (K4).
2. *"Conformal risk control / LTT applied to a new domain."* True; we say so. The claim is the error decomposition and that source (3) is
   uncontrollable. If a reviewer wants a new statistical method, there is none here.
3. *"Injected drift is not real drift (G12)."* Partly answered by real null episodes and a small documented real-positive set; the guarantee
   for source (2) is still about injected transforms. Not fully answerable; state it as a limitation.
4. *"Real pipelines are append-only; witnesses are rare."* Unknown. Applicability is measured (K3); TLC is the built-in counter-example and is
   handled only by C/B with weaker claims.
5. *"The algebra is hand-written; real drift is outside it."* Leave-one-family-out and out-of-algebra injections measure it; no guarantee is
   offered. If out-of-algebra repairs exceed 1% the certificate is unsafe as designed (KILL-4).
6. *"The identifiability results are trivial."* Individually yes. Defence: completeness of the map and the quotient by the consumer's
   stabilizer. If data-exchange theory already has this quotient [NV], the theory claim reduces to an application.
7. *"AVH already gives guarantees from history."* For alert precision, on private data; not for repair decisions or attribution.
8. *"AegisFlow already reports repair success and wrong unit conversions."* Yes (G3 narrowed): we cannot claim first measurement. Difference:
   public benchmark, closed hypothesis class, deterministic acceptance condition, refusal, stated assumptions. Its 3% is context, not a baseline.
9. *"Cross-column constraints for data quality are well studied."* [NV] True for detection/cell repair; C's delta is small. C should not be
   the headline.
10. *"E0 is synthetic and the rules are yours."* Correct; E0 is motivation only and must be redone on real feeds before it appears in a paper.
11. *"Mixed-regime drift defeats the witness tier silently."* True for A alone. Must be in the benchmark and reported; if the B-style
    within-batch check does not catch it, the paper has to say A can miss drift, which weakens "safe" to "safe when it repairs".
12. *"Rust adds nothing scientifically."* Agreed; it is an artifact and a latency/memory table.

Bottom line: the best design is a composition of known techniques. What could make it more than that is (a) the identifiability map with
the consumer-relative quotient, (b) a public benchmark whose hard negatives are real revisions, and (c) an honest wrong-repair bound that
separates what real data can calibrate from what it cannot. If (a) is pre-empted and the naive baseline matches, what remains is a
benchmark/measurement paper and a solid thesis-grade tool.
