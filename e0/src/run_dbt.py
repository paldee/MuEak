import os, json, subprocess, shutil, sys, yaml, duckdb
from common import *
PROJ = os.path.join(HERE, "dbt_proj"); DBT = os.path.join(HERE, "venv", "bin", "dbt")
c0 = duckdb.connect(os.path.join(DATA, "base.duckdb"), read_only=True)
NB = c0.execute("select count(*) from batch").fetchone()[0]
BASE_REV = c0.execute("select sum(price*qty) from batch where order_date between DATE '2025-01-01' and DATE '2025-12-31'").fetchone()[0]; c0.close()
def col(name, tests): return {"name": name, "data_tests": tests}
S1_cols = [col("order_id", ["not_null", "unique"]), col("order_date", ["not_null"]), col("customer_id", ["not_null"]),
    col("status_code", [{"accepted_values": {"arguments": {"values": [1, 2, 3], "quote": False}}}]),
    col("price", [{"between": {"arguments": {"min_value": 0, "max_value": 100000}}}]),
    col("qty", [{"between": {"arguments": {"min_value": 1, "max_value": 100}}}])]
S1_tbl = [{"row_count_between": {"arguments": {"min_value": int(.5*NB), "max_value": int(2*NB)}}}]
S3_extra_cols = {"price": [{"null_fraction_between": {"arguments": {"min_value": 0, "max_value": .05}}}],
    "coupon_code": [{"null_fraction_between": {"arguments": {"min_value": .5, "max_value": .7}}}, {"accepted_values": {"arguments": {"values": ["SAVE10","SAVE20","FREESHIP","VIP5"]}}}],
    "width": [{"between": {"arguments": {"min_value": 0, "max_value": 300}}}, {"null_fraction_between": {"arguments": {"min_value": 0, "max_value": .1}}}],
    "height": [{"between": {"arguments": {"min_value": 0, "max_value": 300}}}, {"null_fraction_between": {"arguments": {"min_value": 0, "max_value": .1}}}],
    "order_date": [{"between": {"arguments": {"min_value": "date '2025-01-01'", "max_value": "date '2025-12-31'"}}}]}
import copy
S3_cols = copy.deepcopy(S1_cols)
for k, v in S3_extra_cols.items():
    ex = next((c for c in S3_cols if c["name"] == k), None)
    if ex: ex["data_tests"] += v
    else: S3_cols.append(col(k, v))
S3_tbl = S1_tbl + [{"columns_exactly": {"arguments": {"columns": BASE_COLS}}}, {"revenue_between": {"arguments": {"min_value": .8*BASE_REV, "max_value": 1.2*BASE_REV}}}]
src = {"version": 2, "sources": [{"name": n, "schema": "main", "tables": [{"name": "batch", "identifier": "batch", "data_tests": t, "columns": c}]}
       for n, t, c in [("raw_s1", S1_tbl, S1_cols), ("raw_s3", S3_tbl, S3_cols)]]}
yaml.safe_dump(src, open(os.path.join(PROJ, "models", "sources.yml"), "w"), sort_keys=False)
env = dict(os.environ, DBT_SEND_ANONYMOUS_USAGE_STATS="false", DO_NOT_TRACK="1", DBT_PROFILES_DIR=PROJ)
out = {}
for scn in SCEN:
    env["E0_DB"] = os.path.join(DATA, scn + ".duckdb")
    for sn, sel in [("S1", "source:raw_s1"), ("S3", "source:raw_s3")]:
        tdir = os.path.join(RES, "dbt_raw", f"{scn}_{sn}"); os.makedirs(tdir, exist_ok=True)
        p = subprocess.run([DBT, "test", "--project-dir", PROJ, "--select", sel, "--target-path", tdir, "--log-path", tdir, "--no-use-colors"], env=env, capture_output=True, text=True)
        rr = os.path.join(tdir, "run_results.json"); checks = []
        if os.path.exists(rr):
            for r in json.load(open(rr))["results"]:
                st = {"pass": "pass", "fail": "fail", "warn": "fail", "error": "error"}.get(r["status"], "error")
                checks.append({"check": r["unique_id"].split(".")[-2] if r["unique_id"].count(".") >= 3 else r["unique_id"], "status": st, "detail": (r.get("message") or "")[:120]})
        if not checks: checks = [{"check": "__suite__", "status": "error", "detail": (p.stdout + p.stderr)[-300:]}]
        out[f"{scn}|dbt-{sn}"] = checks; print(scn, sn, {c["status"] for c in checks}, flush=True)
        for f in os.listdir(tdir):
            if f not in ("run_results.json", "dbt.log"): 
                fp = os.path.join(tdir, f); shutil.rmtree(fp) if os.path.isdir(fp) else os.remove(fp)
json.dump(out, open(os.path.join(RES, "raw_dbt.json"), "w"), indent=1, default=str)
