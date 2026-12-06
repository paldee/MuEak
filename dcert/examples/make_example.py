#!/usr/bin/env python3
"""Regenerates the tiny synthetic example (deterministic). Needs python3 + duckdb (only to write the Parquet file)."""
import csv, random, os
import duckdb
random.seed(7)
here = os.path.dirname(os.path.abspath(__file__))
N = 400
rows_old, rows_new = [], []
for i in range(1, N + 1):
    price = round(random.uniform(10, 900), 2)            # baht: delivery 2 sends satang (x100)  -> REPAIR
    qty = random.randint(1, 20)                          # untouched                              -> PASS
    weight = round(random.uniform(50, 2000), 1)          # delivery 2 sends net = 0.93 * gross    -> REFUSE (definition change)
    clock = random.randint(1700000000, 1730000000)
    rows_old.append((i, price, qty, weight, clock))
    rows_new.append((i, round(price * 100), qty, round(weight * 0.93, 3), clock))
with open(os.path.join(here, "tiny_old.csv"), "w", newline="") as f:
    w = csv.writer(f); w.writerow(["id", "price", "qty", "weight", "last_modified_t"]); w.writerows(rows_old)
con = duckdb.connect()
con.execute("CREATE TABLE t(id BIGINT, price DOUBLE, qty BIGINT, weight DOUBLE, last_modified_t BIGINT)")
con.executemany("INSERT INTO t VALUES (?,?,?,?,?)", rows_new)
con.execute(f"COPY t TO '{os.path.join(here, 'tiny_new.parquet')}' (FORMAT PARQUET)")
