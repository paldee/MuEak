import os, json, warnings; warnings.filterwarnings("ignore")
import duckdb
from soda.scan import Scan
from common import *
c0 = duckdb.connect(os.path.join(DATA, "base.duckdb"), read_only=True)
NB = c0.execute("select count(*) from batch").fetchone()[0]
BASE_REV = c0.execute("select sum(price*qty) from batch where order_date between DATE '2025-01-01' and DATE '2025-12-31'").fetchone()[0]; c0.close()
S1 = f"""
  - missing_count(order_id) = 0
  - missing_count(order_date) = 0
  - missing_count(customer_id) = 0
  - duplicate_count(order_id) = 0
  - invalid_count(status_code) = 0:
      valid values: [1, 2, 3]
  - invalid_count(price) = 0:
      valid min: 0
      valid max: 100000
  - invalid_count(qty) = 0:
      valid min: 1
      valid max: 100
  - row_count between {int(.5*NB)} and {int(2*NB)}
"""
S3 = S1 + f"""
  - schema:
      fail:
        when required column missing: [{", ".join(BASE_COLS)}]
        when wrong column type: {{}}
  - missing_percent(price) <= 5
  - missing_percent(coupon_code) between 50 and 70
  - missing_percent(width) <= 10
  - missing_percent(height) <= 10
  - invalid_count(width) = 0:
      valid min: 0
      valid max: 300
  - invalid_count(height) = 0:
      valid min: 0
      valid max: 300
  - invalid_count(coupon_code) = 0:
      valid values: [SAVE10, SAVE20, FREESHIP, VIP5]
  - min_date >= 0
  - revenue_2025 between {.8*BASE_REV} and {1.2*BASE_REV}:
      revenue_2025 expression: SUM(CASE WHEN order_date BETWEEN DATE '2025-01-01' AND DATE '2025-12-31' THEN price*qty END)
"""
# note: Soda schema check cannot express "no extra columns"; extra-column detection NOT included (documented limitation)
S3 = S3.replace("  - min_date >= 0\n", "")
S3 = S3.replace("  - invalid_count(coupon_code)", "  - failed rows:\n      name: order_date_in_2025\n      fail condition: order_date < DATE '2025-01-01' OR order_date > DATE '2025-12-31'\n  - invalid_count(coupon_code)")
SUITES = {"S1": S1, "S3": S3}
out = {}
for scn in SCEN:
    for sn, body in SUITES.items():
        con = duckdb.connect(os.path.join(DATA, scn + ".duckdb"), read_only=True)
        sc = Scan(); sc.disable_telemetry(); sc.set_scan_definition_name(f"{scn}_{sn}"); sc.set_data_source_name("ddb")
        sc.add_duckdb_connection(con, data_source_name="ddb")
        sc.add_sodacl_yaml_str("checks for batch:\n" + body)
        try: sc.execute()
        except Exception as e: pass
        res = sc.get_scan_results(); checks = []
        for ch in res.get("checks", []):
            checks.append({"check": ch.get("name") or ch.get("definition"), "status": {"pass": "pass", "fail": "fail", "warn": "fail"}.get(ch.get("outcome"), "error") if ch.get("outcome") else "error",
                           "detail": str(ch.get("diagnostics", {}).get("value", ch.get("diagnostics")))[:100]})
        errs = res.get("errors", []) or []
        for e in errs: checks.append({"check": "__scan_error__", "status": "error", "detail": str(e.get("message", e))[:200]})
        if not checks: checks = [{"check": "__suite__", "status": "error", "detail": (sc.get_error_logs_text() or "no results")[:300]}]
        out[f"{scn}|Soda-{sn}"] = checks; con.close()
        print(scn, sn, {c["status"] for c in checks}, flush=True)
json.dump(out, open(os.path.join(RES, "raw_soda.json"), "w"), indent=1, default=str)
