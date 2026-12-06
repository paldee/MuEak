import os, json, sys, warnings
os.environ["GX_ANALYTICS_ENABLED"] = "false"
warnings.filterwarnings("ignore")
import pandas as pd, numpy as np
import great_expectations as gx
import great_expectations.expectations as E
from common import *

base = load_pdf("base"); NB = len(base)  # S2b rules derived from this (seed 11)
BASE_REV = float((base.price * base.qty)[base.order_date.dt.year == 2025].sum())
ctx = gx.get_context(mode="ephemeral")
ds = ctx.data_sources.add_pandas("p")

def S1():
    return [E.ExpectColumnValuesToNotBeNull(column=c) for c in ["order_id","order_date","customer_id"]] + [
        E.ExpectColumnValuesToBeUnique(column="order_id"),
        E.ExpectColumnValuesToBeInSet(column="status_code", value_set=[1,2,3]),
        E.ExpectColumnValuesToBeBetween(column="price", min_value=0, max_value=100000),
        E.ExpectColumnValuesToBeBetween(column="qty", min_value=1, max_value=100),
        E.ExpectTableRowCountToBeBetween(min_value=int(.5*NB), max_value=int(2*NB))]

def S3():
    r = [E.ExpectTableColumnsToMatchSet(column_set=BASE_COLS+["_rev"], exact_match=True),
         E.ExpectColumnValuesToNotBeNull(column="price", mostly=.95),
         E.ExpectColumnValuesToBeBetween(column="width", min_value=0, max_value=300),
         E.ExpectColumnValuesToBeBetween(column="height", min_value=0, max_value=300),
         E.ExpectColumnValuesToNotBeNull(column="width", mostly=.9), E.ExpectColumnValuesToNotBeNull(column="height", mostly=.9),
         E.ExpectColumnValuesToBeBetween(column="order_date", min_value=pd.Timestamp("2025-01-01"), max_value=pd.Timestamp("2025-12-31")),
         E.ExpectColumnValuesToBeInSet(column="coupon_code", value_set=["SAVE10","SAVE20","FREESHIP","VIP5"]),
         E.ExpectColumnSumToBeBetween(column="_rev", min_value=.8*BASE_REV, max_value=1.2*BASE_REV)]
    # null fraction of coupon in [0.5,0.7] -> expressed via not-null mostly bounds (not_null mostly=.3 and null mostly: use unexpected_percent through ExpectColumnValuesToBeNull)
    r += [E.ExpectColumnValuesToNotBeNull(column="coupon_code", mostly=.3), E.ExpectColumnValuesToBeNull(column="coupon_code", mostly=.5)]
    return S1() + r

def S2b():
    r = []
    for c in BASE_COLS:
        s = base[c]; r.append(E.ExpectColumnToExist(column=c))
        r.append(E.ExpectColumnValuesToBeOfType(column=c, type_=str(s.dtype)))
        if s.isna().sum() == 0: r.append(E.ExpectColumnValuesToNotBeNull(column=c))
        nun = s.dropna().nunique()
        if nun <= 10: r.append(E.ExpectColumnValuesToBeInSet(column=c, value_set=sorted(s.dropna().unique().tolist()), mostly=.98))
        elif s.dtype != object and str(s.dtype) not in ("str","string") and c not in ("order_id", "customer_id"):
            r.append(E.ExpectColumnValuesToBeBetween(column=c, min_value=s.min(), max_value=s.max(), mostly=.98))
        elif c in ("order_id", "customer_id"):
            r.append(E.ExpectColumnValuesToBeBetween(column=c, min_value=int(s.min()), max_value=int(s.max()), mostly=.98))
    r.append(E.ExpectTableRowCountToBeBetween(min_value=int(.9*NB), max_value=int(1.1*NB)))
    return r

SUITES = {"S1": S1, "S3": S3, "S2b": S2b}

def run(scn, sname):
    df = load_pdf(scn)
    if "price" in df.columns: df["_rev"] = df.price * df.qty * (df.order_date.dt.year == 2025)
    else: df["_rev"] = np.nan
    ds_name = f"{scn}_{sname}"
    a = ds.add_dataframe_asset(ds_name); bd = a.add_batch_definition_whole_dataframe("b")
    suite = gx.ExpectationSuite(name=ds_name)
    for e in SUITES[sname](): suite.add_expectation(e)
    res = bd.get_batch(batch_parameters={"dataframe": df}).validate(suite).to_json_dict()
    checks = []
    for r in res["results"]:
        cfg = r["expectation_config"]; ex = r.get("exception_info") or {}
        err = bool(ex.get("raised_exception"))
        checks.append({"check": cfg["type"] + ":" + str(cfg["kwargs"].get("column", "")), "status": "error" if err else ("pass" if r["success"] else "fail"),
                       "detail": (str(ex.get("exception_message", ""))[:150] if err else
                                  {k: r["result"].get(k) for k in ("unexpected_percent","observed_value") if k in r["result"]})})
    return checks

if __name__ == "__main__":
    out = {}
    for scn in SCEN:
        for s in SUITES:
            try: out[f"{scn}|GE-{s}"] = run(scn, s)
            except Exception as e: out[f"{scn}|GE-{s}"] = [{"check": "__suite__", "status": "error", "detail": repr(e)[:300]}]
            print(scn, s, {c["status"] for c in out[f"{scn}|GE-{s}"]}, flush=True)
    json.dump(out, open(os.path.join(RES, "raw_ge.json"), "w"), indent=1, default=str)
