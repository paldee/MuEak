import os, numpy as np, pandas as pd, duckdb
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA = os.path.join(HERE, "data"); RES = os.path.join(HERE, "results")
N = 60000
SCEN = ["D0_clean", "D1_rename", "D2_unit_satang", "D3_ce_to_be", "D4_status_remap", "D5_null_sentinel", "D6_swap_wh",
        "D7_drop_coupon", "D8_rename_unit", "D9_gross_to_net", "H1_price_up8", "H2_volume_up30"]
HARD_NEG = {"H1_price_up8", "H2_volume_up30"}
BASE_COLS = ["order_id","order_date","customer_id","price","qty","status_code","coupon_code","width","height"]
MW = np.array([.9,.85,.95,1,1,.95,.9,.95,1,1.05,1.3,1.4]); MW = MW/MW.sum()

def gen(seed, n=N):
    r = np.random.default_rng(seed)
    month = r.choice(12, n, p=MW); day = r.integers(0, 28, n)
    od = (np.array(["2025-%02d-01" % (m+1) for m in month], dtype="datetime64[D]") + day.astype("timedelta64[D]"))
    price = np.round(np.clip(np.exp(r.normal(5.7, 1.0, n)), 30, 3000), 2)
    price[r.random(n) < .02] = np.nan
    coup = r.choice(["SAVE10","SAVE20","FREESHIP","VIP5"], n).astype(object); coup[r.random(n) < .6] = None
    w = np.round(r.uniform(5, 50, n), 1); h = np.round(r.uniform(60, 200, n), 1)
    w[r.random(n) < .05] = np.nan; h[r.random(n) < .05] = np.nan
    return pd.DataFrame({"order_id": np.arange(1, n+1), "order_date": od, "customer_id": r.integers(1, 20001, n),
        "price": price, "qty": r.integers(1, 11, n), "status_code": r.choice([1,2,3], n, p=[.6,.3,.1]),
        "coupon_code": coup, "width": w, "height": h})

def make(scn, seed=12):
    d = gen(seed)
    if scn == "D0_clean": pass
    elif scn == "D1_rename": d["unit_price"] = d["price"]; d["price"] = np.nan
    elif scn == "D2_unit_satang": d["price"] = d["price"]*100
    elif scn == "D3_ce_to_be": pass  # +543 years applied in SQL in gen.py (pandas ns dates overflow)
    elif scn == "D4_status_remap": d["status_code"] = d["status_code"].map({1:"paid",2:"shipped",3:"cancelled"})
    elif scn == "D5_null_sentinel":
        d["price"] = d["price"].fillna(-1); d["coupon_code"] = d["coupon_code"].fillna("N/A")
        d["width"] = d["width"].fillna(-1); d["height"] = d["height"].fillna(-1)
    elif scn == "D6_swap_wh": d["width"], d["height"] = d["height"].copy(), d["width"].copy()
    elif scn == "D7_drop_coupon": d = d.drop(columns=["coupon_code"])
    elif scn == "D8_rename_unit": d["unit_price_satang"] = d["price"]*100; d["price"] = np.nan
    elif scn == "D9_gross_to_net": d["price"] = np.round(d["price"]*0.93, 2)
    elif scn == "H1_price_up8": d["price"] = np.round(d["price"]*1.08, 2)
    elif scn == "H2_volume_up30":
        extra = gen(seed+100).sample(int(.3*N), random_state=seed); extra["order_id"] = np.arange(N+1, N+len(extra)+1)
        d = pd.concat([d, extra], ignore_index=True)
    return d

def con_for(scn):
    return duckdb.connect(os.path.join(DATA, scn + ".duckdb"))

def load_pdf(scn):
    """DataFrame for pandas-based engines; dates as python date objects (object dtype) so BE years do not overflow."""
    c = con_for(scn); df = c.execute("select * from batch").fetchdf(); c.close()
    return df

REPORT_SQL = """select strftime(order_date,'%Y-%m') m, sum(price*qty) rev from batch
 where order_date between DATE '2025-01-01' and DATE '2025-12-31' and cast(status_code as varchar) in ('1','2') group by 1"""
