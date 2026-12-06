#!/usr/bin/env python3
"""PLAN-A data prep v2 (copy of e1_prep_off.py; E1 script frozen, untouched). Adds edit-metadata columns rev, last_updated_t,
last_modified_by next to last_modified_t (NULL if the revision lacks the column; recorded in manifest). Original docstring:
E1 data prep: OpenFoodFacts snapshot (Hugging Face dataset revision) -> small derived Parquet for dcert E1.

Reads ONLY the needed column chunks of food.parquet by HTTP range requests (DuckDB httpfs; nothing is stored raw), flattens
`nutriments` (list<struct>) into one column per nutrient, applies the fixed preprocessing in PREREG_E1_DRAFT.md section 2, keeps hash-buckets
0..9 of 64 (bucket = hash(code) % 64 computed HERE and stored, so the Rust side never depends on a hash function), writes the derived file and a
manifest with sha256. Generic User-Agent; no identity.   usage: e1_prep_off.py --src <url|local.parquet> --out <out.parquet> --manifest <m.json> [--limit N]
"""
import argparse, hashlib, json, sys, time
import duckdb

NUTRIENTS = ["energy-kcal", "energy-kj", "fat", "saturated-fat", "trans-fat", "cholesterol", "carbohydrates", "sugars", "fiber", "proteins",
             "salt", "sodium", "calcium", "iron", "vitamin-c", "vitamin-a", "potassium", "alcohol", "monounsaturated-fat",
             "polyunsaturated-fat", "starch", "polyols", "vitamin-d", "magnesium"]
COUNTS = ["ingredients_n", "additives_n", "scans_n", "unique_scans_n", "nutriscore_score"]
CATS = ["nutriscore_grade", "nova_group", "environmental_score_grade"]
STORED_BUCKETS = 10      # buckets 0..9 of 64
MAX_ABS = 1e7            # |value| above this -> NULL (OFF contains garbage such as 1e27)
DEC = 4                  # round(CAST(x AS DOUBLE), 4)

def colname(n): return n.replace("-", "_") + "_100g"

META = ["rev", "last_updated_t", "last_modified_by"]

def build_sql(src: str, limit, have=()):
    nut = []
    for n in NUTRIENTS:
        v = f"list_extract(list_transform(list_filter(nutriments, lambda x: x.name = '{n}'), lambda x: x.\"100g\"), 1)"
        nut.append(f"CASE WHEN abs(CAST({v} AS DOUBLE)) <= {MAX_ABS} THEN round(CAST({v} AS DOUBLE), {DEC}) END AS {colname(n)}")
    cnt = [f"CAST({c} AS BIGINT) AS {c}" for c in COUNTS]
    cat = [f"{c}" for c in CATS]
    meta = "".join(f"{c}, " if c in have else f"NULL AS {c}, " for c in META)
    lim = f"LIMIT {int(limit)}" if limit else ""
    inner = f"""SELECT code, last_modified_t, {meta}CAST(epoch_ms(created_t * 1000) AS DATE) AS created_date,
        {', '.join(nut)}, {', '.join(cnt)}, {', '.join(cat)},
        CAST(hash(code) % 64 AS INTEGER) AS _bucket, CAST(hash(code || '#g') % 6 AS INTEGER) AS _grp
      FROM read_parquet('{src}') WHERE code IS NOT NULL AND code <> '' {lim}"""
    # keep stored buckets; one row per code (first by last_modified_t desc) so `code` is a valid key
    return f"""SELECT * FROM ({inner}) WHERE _bucket < {STORED_BUCKETS}
      QUALIFY row_number() OVER (PARTITION BY code ORDER BY last_modified_t DESC NULLS LAST) = 1"""

def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""): h.update(b)
    return h.hexdigest()

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", required=True); ap.add_argument("--out", required=True); ap.add_argument("--manifest", required=True)
    ap.add_argument("--limit", type=int, default=0, help="probe only: first N rows (used for synthetic/self tests)")
    a = ap.parse_args()
    con = duckdb.connect()
    if a.src.startswith("http"):
        con.execute("INSTALL httpfs; LOAD httpfs")
        con.execute("SET http_keep_alive=true")
        con.execute("SET threads=2")
    t0 = time.time()
    src = a.src.replace(chr(39), chr(39)*2)
    have = {r[0] for r in con.execute(f"DESCRIBE SELECT * FROM read_parquet('{src}')").fetchall()}
    con.execute(f"COPY ({build_sql(src, a.limit, have)}) TO '{a.out}' (FORMAT PARQUET, COMPRESSION ZSTD)")
    n = con.execute(f"SELECT count(*) FROM read_parquet('{a.out}')").fetchone()[0]
    nn = {c: con.execute(f'SELECT count("{c}") FROM read_parquet(\'{a.out}\')').fetchone()[0] for c in [colname(x) for x in NUTRIENTS] + COUNTS + CATS + META + ["created_date", "last_modified_t"]}
    m = {"src": a.src, "out": a.out, "sha256": sha256(a.out), "rows": n, "non_null": nn, "seconds": round(time.time() - t0, 1),
         "duckdb": duckdb.__version__, "meta_cols_present": sorted(c for c in META if c in have), "preprocessing": {"nutrients": NUTRIENTS, "round_decimals": DEC, "max_abs": MAX_ABS, "stored_buckets": STORED_BUCKETS}}
    json.dump(m, open(a.manifest, "w"), indent=1)
    print(json.dumps({k: m[k] for k in ("rows", "sha256", "seconds")}))

if __name__ == "__main__":
    main()
