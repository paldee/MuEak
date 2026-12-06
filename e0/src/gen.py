import os, duckdb, json, pandas as pd, pyarrow as pa
from common import *
os.makedirs(DATA, exist_ok=True)
# base (seed 11): reference stats for calibrating rules
b = pa.Table.from_pandas(gen(11)); c = duckdb.connect(os.path.join(DATA, "base.duckdb")); c.execute("create or replace table batch as select * replace (cast(order_date as date) as order_date) from b"); c.close()
for s in SCEN:
    d = pa.Table.from_pandas(make(s))
    c = duckdb.connect(os.path.join(DATA, s + ".duckdb")); c.execute("create or replace table batch as select * replace (cast(order_date as date) as order_date) from d")
    if s == "D3_ce_to_be": c.execute("update batch set order_date = order_date + INTERVAL 543 YEAR")
    c.close()
# downstream aggregate vs truth
def rep(scn):
    c = duckdb.connect(os.path.join(DATA, scn + ".duckdb"), read_only=True)
    try: r = dict(c.execute(REPORT_SQL).fetchall())
    except Exception as e: r = {"__error__": str(e)[:200]}
    c.close(); return r
truth = rep("D0_clean"); out = {}
for s in SCEN:
    r = rep(s); tt = sum(truth.values()); rt = sum(v for k, v in r.items() if v is not None and not k.startswith("__"))
    months = {m: (abs((r.get(m) or 0) - truth[m]) / truth[m]) for m in truth}
    out[s] = {"total_rel_err": (rt - tt) / tt, "max_month_abs_rel_err": max(months.values()),
              "agg_wrong_gt1pct": bool(abs(rt - tt) / tt > .01 or max(months.values()) > .01), "legit_change": s in HARD_NEG,
              "total": rt, "truth_total": tt, "rows": None, "report_error": r.get("__error__")}
    c = duckdb.connect(os.path.join(DATA, s + ".duckdb"), read_only=True); out[s]["rows"] = c.execute("select count(*) from batch").fetchone()[0]; c.close()
json.dump(out, open(os.path.join(RES, "aggregate_error.json"), "w"), indent=1)
for s, v in out.items(): print(s, v["rows"], "%.4f" % v["total_rel_err"], "%.4f" % v["max_month_abs_rel_err"], v["agg_wrong_gt1pct"])
