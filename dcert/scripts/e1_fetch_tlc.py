#!/usr/bin/env python3
"""E1 data prep: NYC TLC yellow-taxi monthly Parquet (January of 2015..2025 + 2026-01) -> data dir + manifest (sha256, size, schema).
Generic User-Agent, no identity, sequential, refuses to exceed --cap-bytes (default 1.5 GB) by HEAD sizes before downloading anything.
usage: e1_fetch_tlc.py --dir data/e1/tlc [--cap-bytes N]"""
import argparse, hashlib, json, os, sys, urllib.request
import duckdb
BASE = "https://d37ci6vzurychx.cloudfront.net/trip-data/yellow_tripdata_{ym}.parquet"
MONTHS = [f"{y}-01" for y in range(2015, 2026)] + ["2026-01"]
UA = {"User-Agent": "research-evidence-bot"}

def head(url):
    r = urllib.request.urlopen(urllib.request.Request(url, method="HEAD", headers=UA), timeout=60)
    return int(r.headers["Content-Length"])

def main():
    ap = argparse.ArgumentParser(); ap.add_argument("--dir", required=True); ap.add_argument("--cap-bytes", type=int, default=1_500_000_000)
    a = ap.parse_args(); os.makedirs(a.dir, exist_ok=True)
    sizes = {ym: head(BASE.format(ym=ym)) for ym in MONTHS}
    if sum(sizes.values()) > a.cap_bytes:
        print("STOP: total", sum(sizes.values()), "exceeds cap", a.cap_bytes); sys.exit(42)
    man = {}
    for ym in MONTHS:
        p = os.path.join(a.dir, f"yellow_tripdata_{ym}.parquet")
        if not (os.path.exists(p) and os.path.getsize(p) == sizes[ym]):
            with urllib.request.urlopen(urllib.request.Request(BASE.format(ym=ym), headers=UA), timeout=300) as r, open(p + ".part", "wb") as f:
                while True:
                    b = r.read(1 << 20)
                    if not b: break
                    f.write(b)
            os.replace(p + ".part", p)
        h = hashlib.sha256(open(p, "rb").read()).hexdigest()
        con = duckdb.connect()
        sch = con.execute(f"select name,type from parquet_schema('{p}') where name<>'schema'").fetchall()
        n = con.execute(f"select num_rows from parquet_file_metadata('{p}')").fetchone()[0]
        man[ym] = {"url": BASE.format(ym=ym), "bytes": sizes[ym], "sha256": h, "rows": n, "schema": sch}
    json.dump(man, open(os.path.join(a.dir, "manifest.json"), "w"), indent=1)
    print("ok", len(man), "files", sum(sizes.values()), "bytes")

if __name__ == "__main__":
    main()
