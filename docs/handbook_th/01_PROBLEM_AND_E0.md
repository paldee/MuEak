# บทที่ 1: ปัญหาคืออะไร? และทำไมเครื่องมือตรวจข้อมูลเดิมถึงเอาไม่อยู่ (Problem & E0)

> **เป้าหมายของบทนี้:** อ่านจบแล้วคุณจะเข้าใจ 100% ว่าปัญหา **Silent Schema / Semantic Drift** หน้าตาเป็นยังไง, ทำไมมันถึงร้ายแรง, ทำไมปัญหาจริงๆ ถึงเป็นเรื่อง **"Confounder"** (ตัวแปรกวน) ไม่ใช่แค่การตรวจจับ, และผลการทดลอง **E0** ที่รันจริงกับ Great Expectations, dbt, Soda, Pandera ออกมาเป็นอย่างไร (โดยไม่ต้องเปิดไฟล์ `e0/` เอง)

---

## 1.1 ปูพื้นฐาน Data Pipeline แบบง่ายที่สุด

นึกภาพ **สายพานโรงงานผลิตน้ำผลไม้**:
1. **Upstream (ต้นน้ำ / Source):** สวนผลไม้หรือซัพพลายเออร์ที่ส่งวัตถุดิบ (เช่น ฐานข้อมูลแอป, API ของบริษัทคู่ค้า, ไฟล์ CSV/Parquet จากหน่วยงานภายนอก) — **สำคัญ: ทีมคนอื่นเป็นเจ้าของ เราสั่งห้ามเขาแก้ไม่ได้**
2. **Pipeline (ETL / ELT):** สายพานลำเลียงที่ดึงข้อมูล (`Extract`) มาจัดรูป (`Transform`) แล้วเก็บลงคลังข้อมูล (`Data Warehouse` / `Load`)
3. **Downstream (ปลายน้ำ / Sink & Reports):** ทีมข้อมูลของเราเอง ที่เขียน SQL ไปคำนวณยอดขาย Dashboard หรือส่งให้โมเดล AI

```text
[ต้นน้ำ: Upstream] ──(ส่งไฟล์/API ชุดใหม่)──▶ [สายพาน: Pipeline + Data Quality Check] ──▶ [ปลายน้ำ: SQL Report / Dashboard]
 (ทีมอื่นแก้ได้ตามใจ)                               (ด่านตรวจของเรา)                            (ถ้าข้อมูลเพี้ยน รายงานพัง)
```

### ความแตกต่างระหว่าง `Schema` กับ `Semantics`
* **Schema (โครงสร้าง):** คือ "หน้าตาหัวตาราง" เช่น มีคอลัมน์ชื่อ `price`, ชนิดข้อมูลเป็น `DOUBLE` (ทศนิยม), ยอมให้ว่าง (`nullable`) ได้ไหม
* **Semantics (ความหมาย):** คือสิ่งที่ Schema **ไม่เคยบอก** เช่น `price` ที่เห็นเป็นตัวเลข `150.0` มันคือ **150 บาท** หรือ **150 สตางค์** หรือ **150 ดอลลาร์**? เป็นราคารวม VAT หรือยัง? วันที่ `2569-01-01` เป็น **ค.ศ. หรือ พ.ศ.**?

---

## 1.2 อาการของความเสียหาย: เสียงดัง (Loud) vs เงียบ (Silent)

เวลาต้นน้ำเปลี่ยนข้อมูลโดยไม่บอกปลายน้ำ จะเกิดอาการ 2 แบบ:

| ประเภท | อาการที่เกิด | ตัวอย่าง | ความเสียหาย |
|---|---|---|---|
| **Loud Failure (ล้มแบบเสียงดัง)** | งาน Pipeline ค้าง/Error แจ้งเตือนทันที | ต้นน้ำลบคอลัมน์ `coupon_code` ที่ SQL ปลายน้ำอ้างถึง | **ต่ำ** — งานหยุดแต่ตัวเลขไม่ผิด คนรีบมาแก้ได้ |
| **Silent Failure (พังแบบเงียบ)** | Pipeline ทำงานจบสีเขียวทุกขั้น เครื่องมือเช็กคุณภาพผ่านหมด แต่ตัวเลขในรายงานผิด! | ต้นน้ำเปลี่ยนชื่อ `price` → `unit_price` หรือเปลี่ยนหน่วย `บาท` → `สตางค์` | **สูงมาก** — ผู้บริหารเอาตัวเลขผิดไปตัดสินใจทางธุรกิจแล้ว |

---

## 1.3 อนุกรมวิธานของ Drift (ตาราง 9 แบบ + 2 กรณีหลอก)

ในการทดลอง **E0** โปรเจคนี้จำลองร้านค้าปลีกชื่อ `batch` (60,000 แถวต่อชุด) ที่มีคอลัมน์:
* `order_id` (เลขที่ออเดอร์ 1..60000)
* `order_date` (วันที่ในปี 2025)
* `customer_id` (1..20000)
* `price` (ราคา, ทศนิยม 2 ตำแหน่ง, มี `NULL` 2%)
* `qty` (จำนวนชิ้น 1..10)
* `status_code` (`1` = paid 60%, `2` = shipped 30%, `3` = cancelled 10%)
* `coupon_code` (`NULL` 60%, ที่เหลือเป็น `SAVE10`, `SAVE20`, `FREESHIP`, `VIP5`)
* `width`, `height` (ขนาดสินค้า)

โดยรายงานปลายน้ำ (**Downstream Report**) ที่ผู้บริโภคใช้ คือ SQL ยอดขายรายเดือน:
```sql
SELECT strftime(order_date, '%Y-%m') AS m, SUM(price * qty)
FROM batch
WHERE order_date BETWEEN '2025-01-01' AND '2025-12-31'
  AND CAST(status_code AS VARCHAR) IN ('1', '2')
GROUP BY 1
```

จากนั้นเราฉีดเหตุการณ์ **12 สถานการณ์** (`D0`–`D9` และ `H1`–`H2`) เข้าไป:

### กลุ่มที่ 1: Drift จริงที่ต้องจับ/แก้ (`D1`–`D9`)
1. **`D0_clean`:** ข้อมูลปกติ (แค่สุ่มคนละ Seed เพื่อดูว่าเครื่องมือแจ้งเตือนมั่วไหม)
2. **`D1_rename`:** เปลี่ยนชื่อ `price` → `unit_price` โดยระบบรับเข้าแบบ Permissive ยอมสร้าง `unit_price` เพิ่ม และปล่อยคอลัมน์ `price` เดิมเป็น **`NULL` ทุกแถว** → *ผลต่อรายงาน: ยอดขายตกเป็น `-100%` (เป็น 0)*
3. **`D2_unit_satang`:** เปลี่ยนหน่วย `price` จากบาทเป็นสตางค์ (`price * 100`) → *ผลต่อรายงาน: ยอดขายพุ่ง `+9,900%`*
4. **`D3_ce_to_be`:** เปลี่ยนปี `order_date` จาก ค.ศ. เป็น พ.ศ. (`+543` ปี เช่น 2025 → 2568) → *ผลต่อรายงาน: `WHERE order_date BETWEEN '2025-01-01' AND '2025-12-31'` กรองไม่เจอสักแถว ยอดขาย `-100%`*
5. **`D4_status_remap`:** เปลี่ยนรหัส `status_code` จากเลข `1, 2, 3` เป็นคำว่า `'paid', 'shipped', 'cancelled'` → *ผลต่อรายงาน: `IN ('1', '2')` ไม่ตรงสักแถว ยอดขาย `-100%`*
6. **`D5_null_sentinel`:** เปลี่ยนค่า `NULL` เป็นค่าตัวแทน (Sentinel): `price` ที่ว่างกลายเป็น `-1`, `coupon_code` ที่ว่างกลายเป็น `'N/A'`, `width/height` ที่ว่างกลายเป็น `-1`
7. **`D6_swap_wh`:** สลับข้อมูลระหว่างคอลัมน์ `width` กับ `height` (ตัวเลขยังอยู่ช่วงใกล้เคียงกัน แต่ความหมายกลับด้าน)
8. **`D7_drop_coupon`:** ลบคอลัมน์ `coupon_code` ทิ้ง (รายงานหลักไม่ได้อ่านคอลัมน์นี้ แต่โครงสร้างเปลี่ยน)
9. **`D8_rename_unit`:** เปลี่ยนชื่อ `price` → `unit_price_satang` **พร้อมกับ** คูณ `100` (ซ้อนกัน 2 ชั้น!) → *ผลต่อรายงาน: ยอดขาย `-100%`*
10. **`D9_gross_to_net`:** เปลี่ยนนิยามราคาจากรวมภาษี (Gross) เป็นสุทธิ (Net) คือ **`price * 0.93`** → *ผลต่อรายงาน: ยอดขาย `-7%`* (**ข้อควรระวัง:** อันนี้ไม่ใช่การเปลี่ยนหน่วย แต่เป็นการเปลี่ยน **นิยามทางธุรกิจ** ห้ามเอา `÷ 0.93` มาแก้กลับเองเด็ดขาด!)

### กลุ่มที่ 2: การเปลี่ยนแปลงทางธุรกิจจริง (`H1`, `H2` — Hard Negatives)
* **`H1_price_up8`:** สินค้าขึ้นราคาจริงๆ `8%` (เพราะเงินเฟ้อ/ปรับราคาขาย) → **ห้ามแก้กลับ! ต้อง PASS**
* **`H2_volume_up30`:** ยอดออเดอร์ขายดีขึ้นจริงๆ `+30%` → **ห้ามแจ้งเตือนมั่ว! ต้อง PASS**

---

## 1.4 รู้จัก 4 เครื่องมือมาตรฐาน: Great Expectations, dbt, Soda, Pandera (คืออะไร & Syntax จริง)

ก่อนดูผลทดลอง E0 ต้องรู้จักก่อนว่า 4 ตัวนี้คือ **"เครื่องมือตรวจคุณภาพข้อมูล (Data Quality / Data Validation Tools)"** ที่ทีม Data Engineer ในบริษัทจริงใช้กันแพร่หลายที่สุด (ไม่ได้เขียนขึ้นมาเองเล่นๆ):

### ทำไมต้องลองกับทั้ง 4 ตัวนี้?
1. **พิสูจน์ว่าปัญหาไม่ได้เกิดเพราะเราคิดไปเอง (Gap G7):** ถ้าเครื่องมือมาตรฐานระดับอุตสาหกรรมพวกนี้จับ Drift ได้หมด โปรเจคเรา (`dcert-A`) ก็แทบไม่จำเป็นต้องมี! จึงต้องสร้าง E0 เพื่อทดสอบเป็นหลักฐานเชิงประจักษ์
2. **แต่ละตัวเป็นตัวแทนของวิธีใช้งานคนละสไตล์:** ครอบคลุมทั้ง Python DataFrame, SQL Data Warehouse, YAML-based DataOps, และ Auto-profiling

มาดูทีละตัวพร้อม **Syntax จริงที่รันใน `e0/`** ครับ:

---

#### 1) Great Expectations (GE / GX) — สาย Python Data Engineering
* **คืออะไร / ใช้เพื่ออะไร:** ไลบรารีตรวจคุณภาพข้อมูลยอดนิยมอันดับต้นๆ ของโลก Data Engineering ใช้เขียน "ความคาดหวัง (Expectations)" เป็นภาษา Python เช่น คอลัมน์นี้ห้าม Null, ค่าต้องอยู่ระหว่าง A กับ B แล้วออกรายงาน HTML สวยงาม
* **วิธีเขียน Syntax จริง (`e0/src/run_ge.py`):**
  ```python
  import great_expectations.expectations as E

  # กฎ S1 แบบที่คนทั่วไปเขียน
  E.ExpectColumnValuesToNotBeNull(column="order_id")
  E.ExpectColumnValuesToBeUnique(column="order_id")
  E.ExpectColumnValuesToBeInSet(column="status_code", value_set=[1, 2, 3])
  E.ExpectColumnValuesToBeBetween(column="price", min_value=0, max_value=100000)
  E.ExpectTableRowCountToBeBetween(min_value=30000, max_value=120000)
  ```
* **จุดบอด:** โดยค่าเริ่มต้น `ExpectColumnValuesToBeBetween` จะตรวจเฉพาะแถวที่ไม่ใช่ `NULL` เมื่อ `price` ถูกเปลี่ยนชื่อเป็น `unit_price` แล้วคอลัมน์ `price` กลายเป็น `NULL` ทั้งหมด GE จะรายงาน `unexpected_percent = None` และ **ถือว่าผ่าน (Vacuous pass)!**

---

#### 2) dbt (Data Build Tool) + `dbt test` — สาย SQL Data Warehouse
* **คืออะไร / ใช้เพื่ออะไร:** เครื่องมือมาตรฐานยุค Modern Data Stack ที่ใช้จัดการการแปลงข้อมูลด้วย SQL (`SELECT ...`) ภายใน Warehouse (เช่น DuckDB, Snowflake, BigQuery) มาพร้อมคำสั่ง `dbt test` ที่เขียนกฎไว้ในไฟล์ `.yml` แล้วแปลงเป็น SQL Query ไปดักแถวที่ผิดกฎ
* **วิธีเขียน Syntax จริง (`e0/dbt_proj/models/sources.yml` & `macros/generic_tests.sql`):**
  ```yaml
  # ไฟล์ YAML ประกาศกฎของตาราง batch
  columns:
    - name: order_id
      data_tests:
        - not_null
        - unique
    - name: status_code
      data_tests:
        - accepted_values:
            arguments:
              values: [1, 2, 3]
              quote: false
    - name: price
      data_tests:
        - between:
            arguments:
              min_value: 0
              max_value: 100000
  ```
  เบื้องหลังคำว่า `between` ข้างบน คือไฟล์ SQL Macro จริงในโปรเจค (`generic_tests.sql`) หน้าตาแบบนี้:
  ```sql
  select * from {{ model }}
  where {{ column_name }} is not null
    and ({{ column_name }} < {{ min_value }} or {{ column_name }} > {{ max_value }})
  ```
* **จุดบอด:** ดูบรรทัด `where price is not null and (...)` ใน SQL ข้างบนได้เลย! พอ `price` เป็น `NULL` ทั้งคอลัมน์ เงื่อนไข `is not null` จึงไม่คืนแถวผิดกลับมาเลยสักแถว → `dbt test` ผ่านสีเขียว! ส่วนกรณี `D4` (`status_code` กลายเป็น `'paid'`) DuckDB จะฟ้อง Type Error ตอนเทียบ `'paid'` กับเลข `1, 2, 3`

---

#### 3) Soda (`soda-core` / SodaCL) — สาย YAML อ่านง่ายระดับทีม DataOps
* **คืออะไร / ใช้เพื่ออะไร:** เครื่องมือตรวจสุขภาพข้อมูล (Data Reliability) ที่มีภาษาเฉพาะอ่านง่ายคล้ายภาษาอังกฤษชื่อ **SodaCL** (เขียนเป็น YAML) เพื่อให้ทั้ง Data Engineer และ Analyst เขียนกฎตรวจ SQL/Warehouse ได้เร็ว
* **วิธีเขียน Syntax จริง (`e0/src/run_soda.py`):**
  ```yaml
  checks for batch:
    - missing_count(order_id) = 0
    - duplicate_count(order_id) = 0
    - invalid_count(status_code) = 0:
        valid values: [1, 2, 3]
    - invalid_count(price) = 0:
        valid min: 0
        valid max: 100000
    - row_count between 30000 and 120000
  ```
  *(ในชุดละเอียด S3 เพิ่มกฎ `schema:` เช็กคอลัมน์หาย, `missing_percent(price) <= 5`, และ `failed rows:` เช็กวันที่)*
* **จุดบอด:** `invalid_count(price)` ใน SodaCL ก็นับเฉพาะแถวที่ไม่ Missing เหมือนกัน (แถว `NULL` ไปอยู่ใน `missing_count` ซึ่งคนส่วนใหญ่ไม่ได้เขียนเช็กทุกคอลัมน์) จึงโดน Vacuous pass ใน `D1` และ `D8` เช่นเดียวกับ GE และ dbt

---

#### 4) Pandera — สาย Python Schema Inference & Validation สำหรับ Pandas
* **คืออะไร / ใช้เพื่ออะไร:** ไลบรารีสำหรับตรวจ DataFrame ใน Python (คล้าย Pydantic แต่ทำเพื่อตาราง Pandas/Polars โดยเฉพาะ) จุดเด่นที่สำคัญใน E0 คือมีฟังก์ชัน **`pa.infer_schema(base)`** ที่สแกนตารางเก่าแล้ว **สร้าง Schema + ช่วง Min/Max อัตโนมัติ** โดยไม่ต้องนั่งเขียนกฎเองทีละคอลัมน์!
* **วิธีเขียน Syntax จริง (`e0/src/run_pandera.py` และผล `pandera_inferred_schema.yaml`):**
  ```python
  import pandera.pandas as pa

  # ให้ Pandera เรียนรู้กฎจากตารางเก่า (seed 11) อัตโนมัติ
  schema = pa.infer_schema(base)
  # แล้วนำไปตรวจตารางใหม่
  schema.validate(df, lazy=True)
  ```
  ตัวอย่าง YAML ที่ Pandera สร้างออกมาให้อัตโนมัติจากข้อมูลเก่า:
  ```yaml
  columns:
    price:
      dtype: float64
      nullable: true
      greater_than_or_equal_to: 30.0
      less_than_or_equal_to: 3000.0
    width:
      dtype: float64
      nullable: true
      greater_than_or_equal_to: 5.0
      less_than_or_equal_to: 50.0
  ```
* **จุดบอด:** (1) `price` มี `nullable: true` (เพราะข้อมูลเก่ามี NULL 2%) พอ `D1` ทำ `price` ให้เป็น `NULL` 100% มันก็ **ผ่านเงียบ** เหมือนเดิม! (2) มันตั้งเพดาน `less_than_or_equal_to: 3000.0` เป๊ะๆ พอเกิด `H1` (สินค้าขึ้นราคาจริง 8% สูงสุดเป็น `3240.0`) หรือ `H2` (ได้ `order_id > 60000`) มันก็ **ร้องเตือนผิด (False Alarm)** ทันที!

---

## 1.5 ผลการทดลอง E0: เกิดอะไรขึ้นกับ Great Expectations, dbt, Soda, Pandera?

ใน `e0/` เราทดลองสร้างชุดกฎตรวจข้อมูล 4 ระดับ (เหมือนที่ Data Engineer เขียนใช้กันจริงๆ ในบริษัท):
* **S1 (Typical hand-written):** กฎพื้นฐานที่คนทั่วไปเขียน เช่น `order_id` ห้ามว่าง/ห้ามซ้ำ, `status_code` ต้องเป็น 1/2/3, `price` อยู่ระหว่าง `0..100000`, `qty` อยู่ระหว่าง `1..100`, จำนวนแถวอยู่ระหว่าง `0.5x..2x`
* **S3 (Careful engineer):** กฎระดับวิศวกรสุดเนี้ยบ — เช็คชื่อคอลัมน์ต้องตรงเป๊ะ, อัตรา `NULL` ของ `price <= 5%`, `width/height` ระหว่าง `0..300`, `order_date` ต้องอยู่ในปี 2025, และเช็คยอดรวมรายได้ห้ามเหวี่ยงเกิน `±20%`
* **S2a (`pandera infer_schema`):** ให้ Pandera เรียนรู้ Min/Max/Type จากข้อมูลรุ่นเก่า (Seed 11) อัตโนมัติ
* **S2b (GE profiler emulation):** จำลองตัวสร้างกฎอัตโนมัติแบบ Great Expectations (Min/Max ยอมหลุดได้ 2%, จำนวนแถว `0.9x..1.1x`)

### ตารางผลลัพธ์จริงจาก `e0/RESULTS_E0.md`
*(pass = ผ่านแบบเงียบกริบ, FAIL = จับได้/หยุดเตือน, ERR = โปรแกรมพังกลางคัน)*

| สถานการณ์ | ยอดรายงานเพี้ยน | เพี้ยน>1%? | GE-S1 | dbt-S1 | Soda-S1 | GE-S3 | dbt-S3 | Soda-S3 | Pandera-S2a | GE-S2b |
|---|---|---|---|---|---|---|---|---|---|---|
| **D0_clean** (ปกติ) | 0% | ไม่ | pass | pass | pass | pass | pass | pass | pass | pass |
| **D1_rename** (`price` เป็น NULL) | **-100%** | **ใช่** | **pass** | **pass** | **pass** | FAIL | FAIL | FAIL | **pass** | **pass** |
| **D2_unit_satang** (`×100`) | **+9900%** | **ใช่** | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL |
| **D3_ce_to_be** (`+543` ปี) | **-100%** | **ใช่** | **pass** | **pass** | **pass** | FAIL | FAIL | FAIL | FAIL | FAIL |
| **D4_status_remap** (`'paid'`) | **-100%** | **ใช่** | FAIL | ERR | ERR | FAIL | ERR | ERR | FAIL | FAIL |
| **D5_null_sentinel** (`-1`) | 0% | ไม่ | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL | FAIL |
| **D6_swap_wh** (สลับ กว้าง/สูง) | 0% | ไม่ | **pass** | **pass** | **pass** | **pass** | **pass** | **pass** | FAIL | FAIL |
| **D7_drop_coupon** (ลบคอลัมน์) | 0% | ไม่ | **pass** | **pass** | **pass** | FAIL | FAIL | ERR | FAIL | FAIL |
| **D8_rename_unit** (ชื่อ+หน่วย) | **-100%** | **ใช่** | **pass** | **pass** | **pass** | FAIL | FAIL | FAIL | **pass** | **pass** |
| **D9_gross_to_net** (`×0.93`) | **-7%** | **ใช่** | **pass** | **pass** | **pass** | **pass** | **pass** | **pass** | FAIL | **pass** |
| **H1_price_up8** (ขึ้นราคาจริง 8%) | +8% | จริง (ต้อง pass) | pass | pass | pass | pass | pass | pass | **FAIL (มั่ว)** | pass |
| **H2_volume_up30** (ขายเพิ่มจริง 30%) | +30% | จริง (ต้อง pass) | pass | pass | pass | **FAIL (มั่ว)** | **FAIL (มั่ว)** | **FAIL (มั่ว)** | **FAIL (มั่ว)** | **FAIL (มั่ว)** |

### สรุปบทเรียนสำคัญ 4 ข้อจาก E0
1. **Vacuous Pass (ผ่านแบบว่างเปล่า) คือตัวการหลัก:** ใน `D1` และ `D8` คอลัมน์ `price` กลายเป็น `NULL` ทั้งคอลัมน์ แต่กฎ `price BETWEEN 0 AND 100000` ของ GE, dbt, Soda **ข้ามแถวที่เป็น `NULL` โดยอัตโนมัติ** (ใน SQL `NULL BETWEEN 0 AND 100000` ไม่ถือเป็น row ที่ fail กฎ) ผลคือเช็กผ่านสีเขียว แต่รายงานยอดขายหายไป `-100%`!
2. **S1 เงียบ 6 ใน 9 กรณี** (และ 4 กรณีทำให้รายงานหลักเพี้ยน > 1%)
3. **S3 ขนาดเขียนเนี้ยบสุดๆ ก็ยังพลาด 2 กรณี (`D6` สลับคอลัมน์ กับ `D9` `×0.93`)** แถมพอตั้งกฎยอดขาย `±20%` ก็ไป **แจ้งเตือนมั่ว (`False Alarm`)** เมื่อธุรกิจโตจริง +30% (`H2`)!
4. **กลไกเดียวที่จับ Drift ได้ ดันไปจับความจริงด้วย:** `Pandera` จับ `D9 (×0.93)` ได้เพราะราคาต่ำสุดหลุดจาก 30.0 เป็น 27.9 แต่กลไกเดียวกันนั้นก็ไปร้องเตือนมั่วใน `H1` เพราะราคาสูงสุดทะลุ 3,000 เป็น 3,240!

---

## 1.6 รากของปัญหาที่แท้จริง: Confounding (ตัวแปรกวน)

จากผล E0 ทีมวิจัยจึงสรุปได้ว่า **"การตรวจจับ (Detection)" ไม่ใช่ปัญหาหลัก** (เพราะแค่ตั้ง Min/Max แคบๆ มันก็เตือนได้แล้ว) แต่ปัญหาที่ยังแก้ไม่ได้คือ **"การแยกแยะ (Identification)"**:

$$\text{ข้อมูลใหม่} = g(\text{การเปลี่ยนแปลงทางธุรกิจจริง}(\text{ข้อมูลเก่า}))$$

* ถ้าดูแค่การกระจายของค่าในคอลัมน์เดียว (Marginal Distribution):
  * `D9` ราคาคูณ `0.93` (เปลี่ยนนิยาม — ห้ามแก้) กับ ราคาสินค้าลดลงจริง 7% (ธุรกิจจริง — ห้ามแก้) หรือ `H1` ราคาขึ้นจริง `1.08` กับ เปลี่ยนหน่วยคูณ `1.08` **หน้าตาทางสถิติเหมือนกันเป๊ะ!**
* **ดังนั้นเครื่องมือไหนที่พยายาม "ซ่อมข้อมูลอัตโนมัติ" โดยดูแค่ภาพรวมของคอลัมน์เดียว กำลังเดาสุ่มในเคสที่อันตรายที่สุด**

> **ไปต่อบทที่ 2:** แล้วโปรเจคนี้แก้ปัญหา Confounder นี้อย่างไร? ทำไมถึงเคยคิดไว้ 3 ดีไซน์ (A, B, C) แล้วเลือก A? และคณิตศาสตร์ของ `dcert-A` ทำงานยังไง? อ่านต่อใน [02_PRINCIPLES_AND_MATH.md](file:///d:/kmitl/Thesis/schema-drift-main/schema-drift-main/docs/handbook_th/02_PRINCIPLES_AND_MATH.md)
