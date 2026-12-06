# dcert-A report

Mode `dcert_a`, key `id`, tau 0.05, margin 0.80/0.20 on >= 30 distinguishing rows.

Columns: 3 PASS, 1 REPAIR, 1 REFUSE.

## Repairs

| column | explanation | conflicts | nearest rival (|D|, h only, rival only) |
|---|---|---|---|
| price | price <- price via scale 10^2 | 0.000% of 400 | - |

The repair view is in `repair.sql` (view `batch__repaired`).

## Refusals

| column | class | why | what would resolve it |
|---|---|---|---|
| weight | NON_VOCABULARY_FIT | best fit is an affine transform outside the unit vocabulary: diagnosed, not applied | a declared definition change: the fit is a rate or tax, not a unit; it is diagnosed, never applied |

## Audit: changes on records whose version fields did not move

Edit clock `last_modified_t`. Joined records 400, edited 0, unedited 400. Unedited records with a changed cell (U1): 400 (100.000%); with no version field moved (U2): 400; U1 records whose `last_updated_t` moved: 0.

U1 cells by kind: precision_change 0, constant_factor 400, recount 0, null_backfill 0, null_out 0, recode 0, other 400.

| column | changed | on edited | U1 | U2 | main kinds | example (key: old -> new) |
|---|---|---|---|---|---|---|
| price | 400 | 0 | 400 | 400 | constant_factor 400 | 1: 298.21 -> 29821.0 |
| weight | 400 | 0 | 400 | 400 | other 400 | 1: 819.9 -> 762.507 |

Effect of the unexplained residual on registered queries: not computed in this version.
