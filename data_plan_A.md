# data_plan_A — OFF revisions for PLAN A data phase (written 2026-11-19 BEFORE any fetch)
Owner approval 2026-11-19: holdout ~4 weeks before h0, extra revisions for claim (a), total network transfer <= 60 GB (hard stop, measured by
/proc/net/dev eth0 rx, other traffic included), kept on disk < 300 MB, raw never kept. Source: HF `openfoodfacts/product-database`, `food.parquet`
(sizes/dates from HF tree + commits API, UA `research-evidence-bot`, 2026-11-19). Measured transfer/file-size ratio on earlier streams: 1.046-1.050.
Script: `dcert/scripts/a_prep_off.py` (E1 columns + rev, last_updated_t, last_modified_by; E1 scripts untouched). Output `dcert/data/a/off_<rev8>.parquet`.

| order | tag | revision | commit date (UTC) | food.parquet bytes | est. transfer (x1.05) | reason |
|---|---|---|---|---|---|---|
| 1 | H (holdout) | 8a2ab9ba059276be29acdb51984e9457978a19b6 | 2026-08-26 16:01 | 7,804,668,964 | 8.2 GB | closest commit to h0 minus 28 d (2026-08-26); E2-A test set: manifest only, never opened |
| 2 | h0 | 3dc10b5483b8401e25390ef71b0391726137643d | 2026-09-23 18:38 | 7,887,793,389 | 8.3 GB | re-derive with v2 fields (E1 transfer was unmetered) |
| 3 | a | d8315cc6460f77319e1b211c212f4266de6b746a | 2026-10-21 10:04 | 7,971,858,382 | 8.4 GB | re-derive with v2 fields |
| 4 | b | 09cc74034e7cb41b2f84c348e0dd5f4096aafa53 | 2026-11-17 11:12 | 8,057,404,711 | 8.5 GB | re-derive with v2 fields |
| 5 | c | 3f4070df95af64bf5e97eaa0c0cece0cbc658f53 | 2026-11-18 11:28 | 7,687,736,834 | 8.1 GB | newest, only post-b food change (-4.6% size); prospective b->c pair |
| 6 | m1 | eac88decb8521da9ea25ac7c135cf4b3be9bbdd2 | 2026-07-26 16:01 | 7,702,435,530 | 8.1 GB | ~monthly spread before H (H minus 31 d) |
| 7 | m2 | 1c2d438cd06cc84666105459a3ada42a6cf14612 | 2026-06-25 18:32 | 7,601,221,466 | 8.0 GB | ~monthly spread (H minus 62 d) |

Estimated total 57.6 GB < 60 GB (little margin). Fetch in this order; before each stream, stop if measured cumulative + that stream's estimate > 60 GB
(then the last streams, m2 first, are dropped; no cap exceedance, no retries that re-download). If a stream fails, it is not retried unless the cap allows.
Not chosen: earlier history (2025-10..2026-05, files 4.4-7.5 GB; the 2026-03 jump 4.4 -> 7.4 GB is a size discontinuity worth noting) - out of budget.
Holdout rule: for H, only row count, sha256, schema/column list are looked at.

## Outcome (2026-11-19, measured; eth0 rx, other traffic included)
All 7 streams fetched in the planned order (h0 attempt 1 died with HTTP 499 after 2,078,319,296 B and was re-run; that waste is counted). Measured
transfer/file-size ratio was 1.04-1.07 (H 1.074), higher than the 1.05 plan estimate; the guard used the re-estimated sizes after H.
| tag | rev8 | rows | transfer B | derived B | sha256 |
|---|---|---|---|---|---|
| H | 8a2ab9ba | 732,399 | 8,383,810,281 | 27,285,284 | 94a75a93dc9d0d81049c091f686702f5b4949bfc6bb85fea8d2aa21e1c2506fb |
| h0 (try 1, failed 499) | 3dc10b54 | - | 2,078,319,296 | - | - |
| h0 | 3dc10b54 | 741,555 | 8,261,641,728 | 27,874,680 | c23e48722bd733e489786173372bb3d192ad5ce21e3658783de8fc9754507e4f |
| a | d8315cc6 | 752,486 | 8,344,994,715 | 28,434,355 | e04dfa6ec041aa8235604a90deaffe1d64b00ffa22fbb39a978f9ee9605a052f |
| b | 09cc7403 | 766,821 | 8,444,668,584 | 29,200,331 | e58f7e7f7de378214937c0c16e36a51255739edb205e65eb66ffba0bc3f3dcaa |
| c | 3f4070df | 747,375 | 8,078,144,218 | 28,166,147 | acc79d992925120d8d0a1ec8722dade1b0fba33f8a37017fc20ded421f17c311 |
| m1 | eac88dec | 721,892 | 8,130,909,050 | 26,795,444 | f64e13b606ac6f90a5881daf137308da2afc46e9ab1b8d0203acf994294ab90e |
| m2 | 1c2d438c | 711,220 | 7,981,548,537 | 26,367,379 | 58929fc30094a1c56e195b4501fc94997904faa4fc35abd3c625cbe265e45574 |
Cumulative measured total 59,704,036,409 B (< 60 GB; margin 0.30 GB). Row counts of h0/a/b equal E1's (741,555 / 752,486 / 766,821). Derived data
186 MB in dcert/data/a (gitignored) + 73 MB E1. Manifests tracked in dcert/results/a/manifests/ (data/ is gitignored). H manifest stripped of non-null counts.
Oddity: c has 2.5% fewer rows than b (747,375 vs 766,821), consistent with its smaller file.
