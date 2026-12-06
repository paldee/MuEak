CREATE OR REPLACE VIEW "batch__repaired" AS
SELECT
  CAST("id" AS BIGINT) AS "id",
  CAST(CAST("price" AS DECIMAL(24,6)) * 0.01 AS DOUBLE) AS "price",
  CAST("qty" AS BIGINT) AS "qty",
  CAST("weight" AS DOUBLE) AS "weight",
  CAST("last_modified_t" AS BIGINT) AS "last_modified_t"
FROM read_parquet('examples/tiny_new.parquet');
