| scenario | agg err (total / max month) | wrong>1% | GE-S1 | dbt-S1 | Soda-S1 | GE-S3 | dbt-S3 | Soda-S3 | pandera-S2a | GE-S2b |
|---|---|---|---|---|---|---|---|---|---|---|
| D0_clean | +0.00% / 0.00% | no | pass | pass | pass | pass | pass | pass | pass | pass |
| D1_rename | -100.00% / 100.00% | YES | pass | pass | pass | FAIL | FAIL | FAIL | pass | pass |
| D2_unit_satang | +9900.00% / 9900.00% | YES | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL |
| D3_ce_to_be | -100.00% / 100.00% | YES | pass | pass | pass | FAIL | FAIL | FAIL | FAIL | FAIL |
| D4_status_remap | -100.00% / 100.00% | YES | FAIL | ERR | ERR | FAIL | ERR | ERR | FAIL | FAIL |
| D5_null_sentinel | -0.00% / 0.00% | no | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL |
| D6_swap_wh | +0.00% / 0.00% | no | pass | pass | pass | pass | pass | pass | FAIL | FAIL |
| D7_drop_coupon | +0.00% / 0.00% | no | pass | pass | pass | FAIL | FAIL | ERR | FAIL | FAIL |
| D8_rename_unit | -100.00% / 100.00% | YES | pass | pass | pass | FAIL | FAIL | FAIL | pass | pass |
| D9_gross_to_net | -7.00% / 7.00% | YES | pass | pass | pass | pass | pass | pass | FAIL | pass |
| H1_price_up8 | +8.00% / 8.00% | legit | pass | pass | pass | pass | pass | pass | FAIL | pass |
| H2_volume_up30 | +30.15% / 31.53% | legit | pass | pass | pass | FAIL | FAIL | FAIL | FAIL | FAIL |

pass = SILENT-PASS, FAIL = LOUD-FAIL, ERR = tool error (pipeline stops).

## Counts (drifts D1..D9; D0 control and H1/H2 excluded)

| suite | LOUD-FAIL | ERROR | SILENT-PASS | SILENT-PASS and aggregate wrong>1% | clean control D0 | false alarms on H1,H2 |
|---|---|---|---|---|---|---|
| GE-S1 | 3 | 0 | 6 | 4 | SILENT-PASS | 0/2 (H1:pass, H2:pass) |
| dbt-S1 | 2 | 1 | 6 | 4 | SILENT-PASS | 0/2 (H1:pass, H2:pass) |
| Soda-S1 | 2 | 1 | 6 | 4 | SILENT-PASS | 0/2 (H1:pass, H2:pass) |
| GE-S3 | 7 | 0 | 2 | 1 | SILENT-PASS | 1/2 (H1:pass, H2:FAIL) |
| dbt-S3 | 6 | 1 | 2 | 1 | SILENT-PASS | 1/2 (H1:pass, H2:FAIL) |
| Soda-S3 | 5 | 2 | 2 | 1 | SILENT-PASS | 1/2 (H1:pass, H2:FAIL) |
| pandera-S2a | 7 | 0 | 2 | 2 | SILENT-PASS | 2/2 (H1:FAIL, H2:FAIL) |
| GE-S2b | 6 | 0 | 3 | 3 | SILENT-PASS | 1/2 (H1:pass, H2:FAIL) |

## Checks that fired (non-pass), per cell

- D1_rename / GE-S3: fail:expect_column_values_to_not_be_null:price; fail:expect_table_columns_to_match_set:; fail:expect_column_sum_to_be_between:_rev
- D1_rename / dbt-S3: fail:source_columns_exactly_raw_s3_batch_order_id__order_date__customer_id__price__qty__status_code__coupon_code__width__height; fail:source_null_fraction_between_raw_s3_batch_price__0_05__0
- D1_rename / Soda-S3: fail:missing_percent(price) <= 5
- D2_unit_satang / GE-S1: fail:expect_column_values_to_be_between:price
- D2_unit_satang / dbt-S1: fail:source_between_raw_s1_batch_price__100000__0
- D2_unit_satang / Soda-S1: fail:invalid_count(price) = 0
- D2_unit_satang / GE-S3: fail:expect_column_values_to_be_between:price; fail:expect_column_sum_to_be_between:_rev
- D2_unit_satang / dbt-S3: fail:source_between_raw_s3_batch_price__100000__0; fail:source_revenue_between_raw_s3_batch_184438606_93200096__122959071_28800066
- D2_unit_satang / Soda-S3: fail:revenue_2025 between 122959071.28800066 and 184438606.93200096; fail:invalid_count(price) = 0
- D2_unit_satang / pandera-S2a: fail:price:less_than_or_equal_to(3000.0)
- D2_unit_satang / GE-S2b: fail:expect_column_values_to_be_between:price
- D3_ce_to_be / GE-S3: fail:expect_column_values_to_be_between:order_date; fail:expect_column_sum_to_be_between:_rev
- D3_ce_to_be / dbt-S3: fail:source_between_raw_s3_batch_order_date__date_2025_12_31___date_2025_01_01_
- D3_ce_to_be / Soda-S3: fail:order_date_in_2025
- D3_ce_to_be / pandera-S2a: fail:order_date:less_than_or_equal_to(2025-12-28 00:00:00); fail:order_date:coerce_dtype('datetime64[ns]')
- D3_ce_to_be / GE-S2b: fail:expect_column_values_to_be_between:order_date
- D4_status_remap / GE-S1: fail:expect_column_values_to_be_in_set:status_code
- D4_status_remap / dbt-S1: error:source_accepted_values_raw_s1_batch_status_code__False__1__2__3
- D4_status_remap / Soda-S1: error:__suite__
- D4_status_remap / GE-S3: fail:expect_column_values_to_be_in_set:status_code
- D4_status_remap / dbt-S3: error:source_accepted_values_raw_s3_batch_status_code__False__1__2__3
- D4_status_remap / Soda-S3: error:__suite__
- D4_status_remap / pandera-S2a: fail:status_code:coerce_dtype('int64'); fail:status_code:dtype('int64'); fail:status_code:greater_than_or_equal_to(1.0); fail:status_code:less_than_or_equal_to(3.0)
- D4_status_remap / GE-S2b: fail:expect_column_values_to_be_of_type:status_code; fail:expect_column_values_to_be_in_set:status_code
- D5_null_sentinel / GE-S1: fail:expect_column_values_to_be_between:price
- D5_null_sentinel / dbt-S1: fail:source_between_raw_s1_batch_price__100000__0
- D5_null_sentinel / Soda-S1: fail:invalid_count(price) = 0
- D5_null_sentinel / GE-S3: fail:expect_column_values_to_be_between:price; fail:expect_column_values_to_be_between:width; fail:expect_column_values_to_be_between:height; fail:expect_column_values_to_be_in_set:coupon_code; fail:expect_column_values_to_be_null:coupon_code
- D5_null_sentinel / dbt-S3: fail:source_accepted_values_raw_s3_batch_coupon_code__SAVE10__SAVE20__FREESHIP__VIP5; fail:source_between_raw_s3_batch_height__300__0; fail:source_between_raw_s3_batch_price__100000__0; fail:source_between_raw_s3_batch_width__300__0; fail:source_null_fraction_between_raw_s3_batch_coupon_code__0_7__0_5
- D5_null_sentinel / Soda-S3: fail:invalid_count(price) = 0; fail:missing_percent(coupon_code) between 50 and 70; fail:invalid_count(coupon_code) = 0; fail:invalid_count(width) = 0; fail:invalid_count(height) = 0
- D5_null_sentinel / pandera-S2a: fail:price:greater_than_or_equal_to(30.0); fail:width:greater_than_or_equal_to(5.0); fail:height:greater_than_or_equal_to(60.0)
- D5_null_sentinel / GE-S2b: fail:expect_column_values_to_be_in_set:coupon_code; fail:expect_column_values_to_be_between:width; fail:expect_column_values_to_be_between:height
- D6_swap_wh / pandera-S2a: fail:width:less_than_or_equal_to(50.0); fail:height:greater_than_or_equal_to(60.0)
- D6_swap_wh / GE-S2b: fail:expect_column_values_to_be_between:width; fail:expect_column_values_to_be_between:height
- D7_drop_coupon / GE-S3: fail:expect_column_values_to_be_in_set:coupon_code; fail:expect_column_values_to_not_be_null:coupon_code; fail:expect_column_values_to_be_null:coupon_code; fail:expect_table_columns_to_match_set:
- D7_drop_coupon / dbt-S3: error:source_accepted_values_raw_s3_batch_coupon_code__SAVE10__SAVE20__FREESHIP__VIP5; fail:source_columns_exactly_raw_s3_batch_order_id__order_date__customer_id__price__qty__status_code__coupon_code__width__height; error:source_null_fraction_between_raw_s3_batch_coupon_code__0_7__0_5
- D7_drop_coupon / Soda-S3: error:__suite__
- D7_drop_coupon / pandera-S2a: fail:None:column_in_dataframe
- D7_drop_coupon / GE-S2b: fail:expect_column_values_to_be_in_set:coupon_code; fail:expect_column_to_exist:coupon_code; error:expect_column_values_to_be_of_type:coupon_code
- D8_rename_unit / GE-S3: fail:expect_column_values_to_not_be_null:price; fail:expect_table_columns_to_match_set:; fail:expect_column_sum_to_be_between:_rev
- D8_rename_unit / dbt-S3: fail:source_columns_exactly_raw_s3_batch_order_id__order_date__customer_id__price__qty__status_code__coupon_code__width__height; fail:source_null_fraction_between_raw_s3_batch_price__0_05__0
- D8_rename_unit / Soda-S3: fail:missing_percent(price) <= 5
- D9_gross_to_net / pandera-S2a: fail:price:greater_than_or_equal_to(30.0)
- H1_price_up8 / pandera-S2a: fail:price:less_than_or_equal_to(3000.0)
- H2_volume_up30 / GE-S3: fail:expect_column_sum_to_be_between:_rev
- H2_volume_up30 / dbt-S3: fail:source_revenue_between_raw_s3_batch_184438606_93200096__122959071_28800066
- H2_volume_up30 / Soda-S3: fail:revenue_2025 between 122959071.28800066 and 184438606.93200096
- H2_volume_up30 / pandera-S2a: fail:order_id:less_than_or_equal_to(60000.0)
- H2_volume_up30 / GE-S2b: fail:expect_column_values_to_be_between:order_id; fail:expect_table_row_count_to_be_between:
