# SCHEMA-DRIFT line (opened 2026-11-18 by the owner)
Topic chosen by the owner's friend (a data engineer) for a final-year project / thesis. **Our role: design and prove a solution that is
feasible and clearly different**, implemented in **Rust** where possible, scalable to a journal/conference paper (journal-first).
Input: `inputs/SCHEMA_DRIFT_landscape_2026-11-18.md` (the friend's landscape; it deliberately omits their earlier solution "ReplayGuard").

Rules (same as the whole repo):
- Evidence rule: every claimed problem/gap needs raw snapshots (URL + fetch date) + real numbers + recheck script + cheap repro + independent audit
  (labels VERIFIED-REPRODUCED / VERIFIED-SOURCE / UNVERIFIED / CONTRADICTED / OVERSTATED). "Not found" claims list the exact queries and stay search-level.
- Experiments: protocol/prereg written before running; CPU jobs under `flock /home/user/flyproj/.orchestra/cpucompute.lock (~/research/cpucompute.lock is a symlink to it)`, nice 15, <=4 processes, 1-2 threads.
  The GPU is busy (EFF-ARCH D1) - do not take gpu.lock/cpu.lock.
- Never contact the friend, upstream projects or authors; outside contact is the owner's job. Never put the owner's name/email/identity in any request.
- Never `git commit -a`; stage explicit paths. Kill only by PID. Reply to the owner in Thai.
- The friend must not become a dependency: everything must be runnable from public data.
