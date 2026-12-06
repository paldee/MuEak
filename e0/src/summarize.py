import json, os
from common import *
agg = json.load(open(os.path.join(RES, "aggregate_error.json")))
raw = {}
for f in ["raw_ge.json", "raw_dbt.json", "raw_soda.json", "raw_pandera.json"]: raw.update(json.load(open(os.path.join(RES, f))))
SUITES = ["GE-S1","dbt-S1","Soda-S1","GE-S3","dbt-S3","Soda-S3","pandera-S2a","GE-S2b"]
def outcome(ch):
    st = {c["status"] for c in ch}
    return "LOUD-FAIL" if "fail" in st else ("ERROR" if "error" in st else "SILENT-PASS")
M = {(s, u): outcome(raw[f"{s}|{u}"]) for s in SCEN for u in SUITES}
short = {"LOUD-FAIL": "FAIL", "ERROR": "ERR", "SILENT-PASS": "pass"}
L = ["| scenario | agg err (total / max month) | wrong>1% | " + " | ".join(SUITES) + " |", "|---|---|---|" + "---|" * len(SUITES)]
for s in SCEN:
    a = agg[s]; w = "legit" if a["legit_change"] else ("YES" if a["agg_wrong_gt1pct"] else "no")
    L.append(f"| {s} | {a['total_rel_err']*100:+.2f}% / {a['max_month_abs_rel_err']*100:.2f}% | {w} | " + " | ".join(short[M[(s, u)]] for u in SUITES) + " |")
L += ["", "pass = SILENT-PASS, FAIL = LOUD-FAIL, ERR = tool error (pipeline stops).", "", "## Counts (drifts D1..D9; D0 control and H1/H2 excluded)", "",
      "| suite | LOUD-FAIL | ERROR | SILENT-PASS | SILENT-PASS and aggregate wrong>1% | clean control D0 | false alarms on H1,H2 |", "|---|---|---|---|---|---|---|"]
ds = [s for s in SCEN if s.startswith("D") and s != "D0_clean"]
for u in SUITES:
    c = lambda o: sum(M[(s, u)] == o for s in ds)
    sw = sum(M[(s, u)] == "SILENT-PASS" and agg[s]["agg_wrong_gt1pct"] for s in ds)
    L.append(f"| {u} | {c('LOUD-FAIL')} | {c('ERROR')} | {c('SILENT-PASS')} | {sw} | {M[('D0_clean', u)]} | {sum(M[(h, u)] != 'SILENT-PASS' for h in HARD_NEG)}/2 ({', '.join(h[:2]+':'+short[M[(h,u)]] for h in sorted(HARD_NEG))}) |")
L += ["", "## Checks that fired (non-pass), per cell", ""]
for s in SCEN:
    for u in SUITES:
        bad = [c for c in raw[f"{s}|{u}"] if c["status"] != "pass"]
        if bad: L.append(f"- {s} / {u}: " + "; ".join(f"{c['status']}:{c['check']}" for c in bad)[:600])
open(os.path.join(HERE, "RESULTS_TABLES.md"), "w").write("\n".join(L) + "\n"); print("\n".join(L[:40]))
