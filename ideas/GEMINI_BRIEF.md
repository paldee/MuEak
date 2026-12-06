You are a research ideation partner. Problem (data engineering): SCHEMA / SEMANTIC DRIFT in data pipelines.
Upstream sources (app databases, vendor APIs, external CSV/JSON files) change structure or meaning without the downstream team deciding it.
Examples: rename price->unit_price (auto-schema ingestion adds the new column, old column becomes NULL, SUM silently drops);
unit change baht->satang (same name/type, values x100); calendar CE->Buddhist Era (+543 years); category codes 1,2,3 -> "paid","pending";
null sentinel NULL -> -1 / "N/A"; swapped columns width<->height; combined rename+unit; business definition change (gross->net revenue).
Hard negatives: real-world value changes (prices really rose) must NOT be "fixed".
What exists: detection is largely solved (TFDV, Deequ, Auto-Validate-by-History KDD'23 with precision guarantees); schema matching
(Cupid, COMA, Similarity Flooding, distribution-based EMD matching, Valentine, LLM matchers) gives candidate pairs + scores but no
guarantee in context; self-healing/agentic pipeline papers (2025-2026) give architectures (monitor->diagnose->policy->approve->fix) and
measure recovery time / human effort, NOT the correctness of the fix; schema-evolution theory (PRISM SMOs, Hecataeus/Manousis policies)
assumes the change is declared. Gaps: no measured wrong-auto-fix rate; no statistically guaranteed decision to repair vs quarantine;
no public semantic-drift benchmark with ground truth; verifying a proposed fix without DDL/metadata; separating drift from real change.
Constraints: a small team, one laptop (CPU + 8 GB GPU), implementation in Rust preferred, target a Q1 journal or good DB/DE venue.
TASK: propose 8 solution mechanisms that are genuinely DIFFERENT from (i) more detectors and (ii) agentic LLM self-healing architectures.
Prefer mechanisms with a mathematical guarantee or a certificate (e.g. invertibility/algebraic structure of transformations, conformal
risk control, information-theoretic identifiability, program synthesis with verification, provenance/lineage algebra, replay/counterfactual
checks on aggregates). For each: name, core idea (3-5 sentences), what exactly is guaranteed or measured, which drift types it covers and
which it cannot, the cheapest experiment to falsify it on public data, the closest prior work you know and why yours differs, and a
Rust-friendly implementation sketch. Then rank them by (feasibility for a small team) x (novelty) x (publishability). Be honest about
what is likely already published. Do not invent citations; mark any citation you are not sure of as "unsure".
