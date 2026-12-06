# บทที่ 5: คู่มืออ่านโค้ด Rust แบบจับมือทำ (Code Walkthrough)

> **เป้าหมายของบทนี้:** ต่อให้คุณไม่เคยเขียนภาษา Rust มาก่อน อ่านบทนี้จบคุณจะอ่านโค้ดในโฟลเดอร์ `dcert/` รู้เรื่องหมด รู้ว่าข้อมูลไหลจากไหนไปไหน ฟังก์ชันไหนทำอะไร และโค้ดแต่ละบล็อกแปลเป็นภาษาคนว่าอย่างไร **โดยไม่ต้องเปิดไฟล์โค้ดอื่นสลับไปมาเลย**

---

## 5.1 ปูพื้นฐาน Rust 6 เรื่อง (รู้แค่นี้ก็อ่านโค้ดทั้งโปรเจคได้!)

1. **`Crate` (เครต) และ `Cargo.toml`:**
   * ในภาษา Python เรียก Package/Module, ใน Rust เรียก **Crate**
   * โปรเจค `dcert` เป็น **Workspace** ที่รวม 5 Crates ไว้ด้วยกัน: `dc-core`, `dc-io`, `dc-engine`, `dc-gen`, `dc-cli`
   * ไฟล์ `Cargo.toml` คือไฟล์ประกาศชื่อและ Library ภายนอกที่ใช้งาน (คล้าย `requirements.txt` / `package.json`)
2. **`struct` (โครงสร้างข้อมูล):** เหมือน Class ที่เก็บแต่ตัวแปร (ไม่มี Inheritance) เช่น `struct Params { pub tau: f64, ... }`
   * `pub` = Public (ไฟล์อื่นเรียกใช้ได้ ถ้าไม่มี `pub` คือใช้ได้แค่ในไฟล์นั้น)
   * `impl Params { ... }` = ส่วนเขียน Method (ฟังก์ชันประจำ struct นั้น)
3. **`enum` (ตัวเลือกแบบจำกัด):** ใช้เยอะมากในโปรเจคนี้! Rust อนุญาตให้แต่ละตัวเลือกของ `enum` แบกข้อมูลข้างในต่างกันได้ด้วย เช่น:
   ```rust
   pub enum Core {
       Identity,                                          // ไม่มีข้อมูลเสริม
       Scale { k: i32 },                                  // แบกเลขยกกำลัง k
       Affine { num: i64, den: i64, offset_micro: i64 },  // แบกเศษส่วนและ offset
       YearOffset { k: i32 },                             // แบกจำนวนปี (+543 / -543)
       Recode { map: Vec<(String, String)> },             // แบกตารางคู่ (เก่า, ใหม่)
   }
   ```
4. **`Option<T>` (ค่าที่อาจเป็น NULL):** ใน Rust ไม่มี `null` แบบ Java/Python แต่บังคับใช้ `Option`:
   * `Some(ค่า)` = มีค่าอยู่ข้างใน
   * `None` = ว่างเปล่า (เทียบเท่า `NULL` ใน SQL!)
   * ในโค้ดนี้ เราจะเห็น `Vec<Option<i128>>` เต็มไปหมด — อ่านว่า **"ลิสต์ของตัวเลขที่แต่ละช่องอาจเป็นเลขหรือ `NULL` ก็ได้"**
5. **`Result<T>` และเครื่องหมาย `?`:** ใช้จัดการ Error
   * `Ok(ผลลัพธ์)` = สำเร็จ, `Err(สาเหตุ)` = พัง
   * เวลาเห็น `db.load(...)?;` เครื่องหมาย `?` ท้ายบรรทัดแปลว่า **"ถ้าฟังก์ชันนี้ Error ให้เด้งออกจากฟังก์ชันปัจจุบันแล้วส่ง Error กลับไปทันที ถ้าสำเร็จให้แกะเอาค่าข้างในมาใช้ต่อ"**
6. **`match` (แยกกรณี):** เหมือน `switch-case` ที่เก่งกว่ามาก เพราะเช็กได้ทั้งค่า `Some`/`None` และ `enum` ทุกกรณี:
   ```rust
   match (old, new) {
       (None, Some(_)) => return CellKind::NullBackfill, // เดิมว่าง ใหม่มีค่า
       (Some(_), None) => return CellKind::NullOut,      // เดิมมีค่า ใหม่ว่าง
       _ => {}                                           // กรณีอื่นๆ (_ คือ wildcard)
   }
   ```
   *(ทิปเพิ่มเติม: ใน Rust บรรทัดสุดท้ายของฟังก์ชันหรือบล็อก `{ ... }` ที่ **ไม่มีเซมิโคลอน `;`** คือค่า `return` อัตโนมัติ! และ `&` คือการยืมค่ามาอ่านโดยไม่ก๊อปปี้ใหม่)*

---

## 5.2 ภาพรวมการไหลของข้อมูลใน `dcert check-a` (End-to-End Flow)

เวลาเราพิมพ์คำสั่ง:
`dcert check-a --old old.csv --new new.parquet --key id --out out/verdict.json`

โค้ดจะวิ่งผ่านลำดับขั้นดังนี้:
```text
[1. dc-cli/src/main.rs & check_a.rs]
    รับค่า flag จาก command line (--old, --new, --key, --tau, --guards-only)
           │
           ▼
[2. dc-io/src/lib.rs]
    เปิด DuckDB ใน RAM → โหลด old เป็นตาราง ref_t, new เป็นตาราง new_t
    → JOIN ด้วย --key → ดึงแถวพยานออกมาเป็น Witnesses
    (ตัวเลขทุกตัวถูกคูณ 1,000,000 เป็น i128 micro-units)
           │
           ▼
[3. dc-engine/src/dcert_a.rs]  ──เรียกใช้──▶  [dc-engine/src/fit.rs & dc-core/src/transform.rs]
    วนลูปทีละคอลัมน์ใน ref_t:
      (a) สร้างสมมติฐานคู่แข่งทุกตัว (Scale, YearOffset, Recode, Sentinel, Affine, ข้ามคอลัมน์ Swap/Rename)
      (b) คัดผู้ชนะอันดับ 1 (rate ต่ำสุด → ซับซ้อนน้อยสุด → ลำดับคอลัมน์)
      (c) วิ่งผ่านด่าน Refusal 8 ขั้น (HeavyRevision → NonVocabulary → NearConstant → Recode → FewWitnesses → Distinguishing-Set Margin → MixedRegime → PartialUnit)
      (d) ถ้ามีคอลัมน์ใดได้ REPAIR → เรียก view_sql() สร้างคำสั่ง SQL View
           │
           ▼
[4. dc-engine/src/audit.rs]
    (ถ้าไม่ปิด audit) JOIN ref_t กับ new_t เช็ก edit_clock (เช่น last_modified_t)
    แยกนับ U1, U1r, U2 และจัดหมวดเซลล์ที่เปลี่ยนเป็น 7 ชนิด (precision_change, recount, ...)
           │
           ▼
[5. dc-engine/src/report.rs & dc-cli/src/check_a.rs]
    เขียน 3 ไฟล์: verdict.json + verdict.md + repair.sql (ถ้ามี REPAIR)
    คืน Exit Code: 0 (PASS หมด), 10 (REPAIR ไม่มี REFUSE), 20 (มี REFUSE), 2 (Error)
```

---

## 5.3 แกะโค้ดทีละไฟล์ (สำคัญเรียงจากแกนกลางออกนอก)

### ไฟล์ที่ 1: `dc-core/src/transform.rs` (ไวยากรณ์ของ Transform)
ไฟล์นี้กำหนดว่าเครื่องมือรู้จักการแปลงอะไรบ้าง และแปลงกลับเป็น SQL ยังไง:

```rust
pub const SCALE_VOCAB: std::ops::RangeInclusive<i32> = -6..=6;
pub const YEAR_VOCAB: [i32; 2] = [543, -543];
```
* **ความหมาย:** อนุญาตเฉพาะตัวคูณ $10^{-6}$ ถึง $10^6$ และปี $\pm 543$
* **ฟังก์ชัน `in_vocabulary(&self) -> bool`:**
  * `Core::Identity` → `true`
  * `Core::Scale { k }` → `true` (เมื่อ $k \in [-6, 6]$ และ $k \neq 0$)
  * `Core::YearOffset { k }` → `true` (เมื่อ $k = 543$ หรือ $-543$)
  * `Core::Affine { .. }` → **`false` เสมอ!** (ห้ามซ่อมอัตโนมัติเด็ดขาด)
  * `Core::Recode { map }` → เช็กว่าค่าปลายทางไม่ซ้ำกัน (`imgs.len() == map.len()`) นั่นคือต้องเป็นฟังก์ชัน 1-ต่อ-1 (Injective)
* **ฟังก์ชัน `inverse_expr(...)`:** สร้างสูตร SQL ของ **ฟังก์ชันผกผัน ($g^{-1}$)** เช่น ถ้าต้นทางคูณ $10^2$ (`k = 2`) ตอนสร้าง View ซ่อมกลับ มันจะคูณด้วย `pow10_lit(-2)` ซึ่งก็คือ `0.01`:
  * `Scale { k: 2 }` → `CAST(CAST("price" AS DECIMAL(24,6)) * 0.01 AS DOUBLE)`
  * `YearOffset { k: 543 }` → `CAST(CAST("date" AS DATE) - INTERVAL 543 YEAR AS DATE)`
  * `Recode` → `CASE "status" WHEN 'paid' THEN 1 WHEN 'shipped' THEN 2 ... ELSE NULL END`
  * ถ้ามี `null_to` (เช่น `-1`) จะครอบข้างนอกด้วย `CASE WHEN "col" = -1 THEN NULL ELSE ... END`

---

### ไฟล์ที่ 2: `dc-io/src/lib.rs` (DuckDB และการดึง Witnesses)
หัวใจของไฟล์นี้อยู่ที่การแปลงค่าจาก DuckDB มาเป็น Array ในหน่วยความจำอย่างแม่นยำ:

1. **การแปลงตัวเลขเป็น Micro-units (`col_exprs`):**
   ```rust
   let num = format!("CASE WHEN isfinite(CAST({q} AS DOUBLE)) THEN CAST(ROUND(CAST({q} AS DOUBLE) * 1000000) AS HUGEINT) END");
   ```
   * `isfinite(...)` กันค่า `NaN` / `Infinity` ให้กลายเป็น `NULL`
   * คูณ `1,000,000` แล้วปัดเศษเป็น `HUGEINT` (128-bit integer ใน DuckDB ซึ่งตรงกับ `i128` ใน Rust)
   * ถ้าคอลัมน์เป็น `Int` ระบบจะดึงมา **ทั้ง** รูปตัวเลข `num` (`i128`) **และ** รูปข้อความ `txt` (`String`) เพราะคอลัมน์จำนวนเต็มอย่าง `status_code = 1, 2, 3` อาจถูก Recode เป็นคำว่า `'paid', 'shipped', 'cancelled'` ได้!

2. **การตรวจ Key ปลอม (`key_validity`):**
   * เช็กว่า `key` มีอยู่ในทั้งสองตาราง และ `count(*) = count(DISTINCT key)` ในทั้งคู่ (ห้ามซ้ำ ห้าม Null)
   * JOIN กันแล้วเช็กทุกคอลัมน์อื่นที่ชื่อเหมือนกัน:
     ```rust
     if agree * 2 <= others.len() {
         rep.reason = Some("key validity test failed: ... (reused or unstable surrogate key)");
     }
     ```
     แปลว่า: คอลัมน์ชื่อเดียวกันเกินครึ่งต้องมีค่าตรงกันอย่างน้อย 50% ของแถว ถ้าไม่ถึงแปลว่าเลขคีย์นั้นถูกสร้างใหม่คนละความหมาย (เช่น `1..60000` จาก Seed 11 กับ Seed 12)

---

### ไฟล์ที่ 3: `dc-engine/src/fit.rs` (ตัวสร้างสมมติฐานและนับ Conflict)
สำหรับคู่คอลัมน์เก่า `x` กับคอลัมน์ใหม่ `y` (ไม่จำเป็นต้องชื่อเดียวกัน!):

1. **แบ่งครึ่ง Fit / Certify (`fit = (0..n).step_by(2)`):**
   * เอาเฉพาะแถวเลขคู่ (`0, 2, 4, ...`) มาคำนวณหา Sentinel, Median Ratio, Theil-Sen, และ Contingency Table เพื่อไม่ให้ Overfit กับทุกแถว
2. **ฟังก์ชันเทียบตัวเลขแบบคูณไขว้ (`num_mask`):**
   ```rust
   (Some(xv), Some(yv)) => {
       let lhs = *yv as i128 * den;
       let rhs = *xv as i128 * num + off * den;
       (lhs - rhs).abs() > tol * den
   }
   ```
   * คืนค่า `true` เมื่อ **ขัดแย้ง (Conflict)**
   * สำหรับ `Scale` ใน Vocabulary: `off = 0` และ `tol = 0` → ต้องเท่ากันเป๊ะหลังคูณไขว้!
   * สำหรับ `Affine` (Diagnostic only): ยอม `tol = q / 2` (ครึ่งหนึ่งของ Decimal quantum เพื่อรองรับการปัดทศนิยม เช่น `× 0.93`)
3. **การหา Affine ใน `numeric_cands`:**
   * **Median Ratio:** คำนวณ `y / x` ของทุกแถวใน Fit half แล้วเอาค่ามัธยฐาน จากนั้นแปลงเป็นเศษส่วนส่วน 100, 1000, 10000 (เช่น `0.93` → `93/100`)
   * **Theil-Sen (จับกรณีมีทั้งตัวคูณและตัวบวก `c*x + b`):** เรียงข้อมูลตาม `x`, จับคู่ครึ่งแรกกับครึ่งหลังคำนวณความชัน $\frac{y_{j+h}-y_j}{x_{j+h}-x_j}$ แล้วเอามัธยฐาน จากนั้นหา intercept `b = median(y - c*x)`
4. **การหา Recode ใน `cat_cands`:**
   * นับคู่ `(old_val, new_val)` ลงตาราง `cont` (Contingency table) สำหรับแต่ละ `old_val` เลือก `new_val` ที่พบบ่อยสุด
   * เช็กความสมบูรณ์ (`incomplete`):
     * ถ้า `old_val` บางตัวใน `ref_domain` มีพยานน้อยกว่า `min_code_support` (10 แถวใน `dcert-A`) → ฟ้อง incomplete!
     * ถ้าในตารางใหม่ทั้งก้อน (`new_domain`) มีรหัสใหม่ที่ไม่เคยโผล่ในแถวพยานเลย → ฟ้อง incomplete! (ป้องกันการแปลงกลับไม่ได้)

---

### ไฟล์ที่ 4: `dc-engine/src/dcert_a.rs` (หัวใจหลักของ `dcert-A`)
มาดู **โครงสร้าง `Cand`** ที่ส่งต่อมาจาก `fit.rs`:
* `new_name`: ชื่อคอลัมน์ใหม่ที่กำลังทดลองอ่าน
* `t`: `Transform`
* `m_all`: จำนวนแถวพยานทั้งหมด, `conf_all`: จำนวนแถวที่ขัดแย้ง
* `mask: Vec<bool>`: ลิสต์ `true/false` ความยาว `m_all` (ไว้ทำ Distinguishing-Set Test!)

**การให้คะแนนผู้ชนะ (`best_index`):**
```rust
rate(p).partial_cmp(&rate(q)).unwrap()
    .then(complexity(p, ref_name).cmp(&complexity(q, ref_name)))
    .then(p.new_idx.cmp(&q.new_idx))
```
เรียงลำดับความสำคัญ 3 ชั้น: (1) อัตราขัดแย้ง `conf_all / m_all` ต่ำสุด → (2) ซับซ้อนน้อยสุด (`Identity=0`, `Scale/YearOffset=2`, `Recode=3`, `Affine=4`, บวก 1 ถ้าย้ายชื่อคอลัมน์, บวก 1 ถ้ามี `null_to`) → (3) ลำดับคอลัมน์

**ลำดับการตัดสินใจใน `check_a()` (บรรทัด 466–635):**
วนลูปทีละคอลัมน์ `a` ในตารางอ้างอิง:
1. ถ้า `a.name == o.key` → ข้ามเป็น `PASS`
2. ดึงผู้สมัครทั้งหมดจาก `column_cands()` แล้วเลือกตัวที่ 1 (`best`)
3. **ด่าน 1 (`HeavyRevision`):** ถ้า `rate(best) > 0.05` → `REFUSE(HeavyRevision)`
4. *(ถ้าเปิด `--guards-only` จะตัดจบตรงนี้โดยเช็กแค่ `in_vocabulary`, `inf >= 30`, `!incomplete` แล้วตอบเลย)*
5. **ด่าน 2 (`NonVocabularyFit`):** ถ้า `best` เป็น `Core::Affine` → `REFUSE(NonVocabularyFit)`
6. **ด่าน 3 (`NearConstantTarget`):** นับ `top_share` ของคอลัมน์ปลายทาง ถ้าเป็น `Recode` และค่าที่บ่อยสุดกินพื้นที่ $\ge 95\%$ (และ $n \ge 30$) → `REFUSE(NearConstantTarget)`
7. **ด่าน 4 (`AmbiguousRecode`):** เช็ก `incomplete` หรือไม่ 1-ต่อ-1 (`!in_vocabulary()`) → `REFUSE(AmbiguousRecode)`
8. **ด่าน 5 (`FewWitnesses`):** ถ้าไม่ใช่ Identity ชื่อเดิม และแถวพยานไม่ว่าง `< 30` → `REFUSE(FewWitnesses)`
9. **ด่าน 6 (Distinguishing-Set Test กับคู่แข่งทุกตัว `r`):**
   * คำนวณ `dist = distinguishing(&best.mask, &r.mask)`
   * ถ้า `margin_ok(&dist, p)` เป็น `false` (คือ $|D| < 30$ หรือชนะ $< 80\%$ หรือคู่แข่งถูก $> 20\%$):
     * เช็ก `batch_difference(&db, best, r, ...)` (ด้วย `TRY_CAST` จาก `inverse_expr_try` ตาม Deviation E2A-D2)
     * ถ้าคืน `Some(0)` แปลว่าบนตารางใหม่ทั้งก้อนให้ค่าเท่ากันเป๊ะ → ข้ามไปได้ (Repair-equivalent!)
     * ถ้าไม่เท่ากัน → `REFUSE(ambiguity_class(best, r))` (แยกเป็น `AmbiguousScale`, `AmbiguousSwap`, หรือ `AmbiguousRecode`)
10. **ด่าน 7 (`MixedRegime`):** เฉพาะคอลัมน์ตัวเลข (ไม่ใช่ Date) ที่ไม่เป็น Monotone (`is_monotone` เช็กว่าถ้ามีแถวเปลี่ยน $\ge 100$ แถวและ $\ge 95\%$ เพิ่มขึ้น ให้ข้ามเช็กนี้ เพื่อไม่ให้พังกับ `created_date` หรือ counter) → ใช้ DuckDB หา `quantile_cont(abs(v), 0.5)` (มัธยฐาน) หลังซ่อมแล้วเทียบระหว่าง `_fresh` กับ witness ถ้า $|\log_{10}(\text{fresh}/\text{witness})| > 0.5$ → `REFUSE(MixedRegime)`
11. **ด่าน 8 (`PartialUnit` หลังจบลูปทุกคอลัมน์):**
    * ใช้โครงสร้าง **Union-Find (`partial_unit_violations`)** จับกลุ่มคอลัมน์ที่อ่านข้อมูลจากชื่อของคอลัมน์อื่น (เช่น `A ← B` และ `B ← A`)
    * ถ้าในกลุ่มเดียวกันมีบางตัวได้ `REPAIR` แต่บางตัวโดน `REFUSE` หรือ `PASS` → ปรับตัวที่ได้ `REPAIR` ให้กลายเป็น `REFUSE(PartialUnit)` ทั้งหมด!
12. สุดท้าย ถ้ามีอย่างน้อย 1 คอลัมน์ที่ได้ `REPAIR` → สร้าง `repair_sql = Some(view_sql("batch__repaired", ...))`

---

### ไฟล์ที่ 5: `dc-engine/src/audit.rs` (การตรวจจับเซลล์เปลี่ยนลับหลัง)
* ใช้ SQL `IS DISTINCT FROM` (เทียบ NULL-safe เช่น `NULL` vs `5` นับว่าต่าง, `NULL` vs `NULL` นับว่าเท่า)
* นับ 3 ระดับ:
  * `U1`: ค่าเปลี่ยน แต่ `edit_clock` (`last_modified_t`) ไม่เปลี่ยน
  * `U1r`: `U1` และ `rev` ก็ไม่เปลี่ยน
  * `U2`: `U1` และ `other_clocks` (`rev`, `last_updated_t`) ทั้งหมดไม่เปลี่ยน
* **ฟังก์ชัน `classify_cell`:** จัดหมวดตามลำดับตายตัว (`TAXONOMY_ORDER`):
  1. `None → Some` = `NullBackfill`
  2. `Some → None` = `NullOut`
  3. `Text` หรือ `int_as_category` (เช่น `nova_group`) = `Recode`
  4. `Date` = `Other`
  5. `Int`: ถ้าคูณ/หาร $10^k$ ($k \in 1..6$) = `ConstantFactor`, ไม่งั้น = `Recount`
  6. `Num`: แปลงข้อความทศนิยมเป็น Fixed-point `1e-12` (`parse_dec`), ถ้าตัวที่ทศนิยมยาวกว่าถูกปัด (`round_to`) แล้วเท่ากับตัวสั้นกว่าพอดี = `PrecisionChange` (เช่น `423.0` vs `423.0769` ปัด 0 ตำแหน่งได้ `423`), ไม่งั้นเช็ก $10^k$ = `ConstantFactor`, นอกนั้น = `Other`

---

### ไฟล์ที่ 6: `dc-engine/src/pipeline.rs` & `replay.rs` & `stats.rs` (ของ E1 เดิม)
* `pipeline.rs` (`check` / `check_ex`): ใช้สถาปัตยกรรมเก่าที่แบ่ง 5 Clauses (`explained` ใช้ `allowed_conflicts(m, rho+)` จาก `stats.rs`, `coverage`, `uniqueness_mod_q` โดยรัน Replay Query $Q$ ของจริง, `lossless`, `replay`) — ปัจจุบันเก็บไว้เป็น Legacy สำหรับเปรียบเทียบ Ablation และอ้างอิงผลลบ E1 เท่านั้น
* `replay.rs`: มีฟังก์ชัน `view_sql()` ที่ `dcert_a.rs` ยืมมาใช้สร้าง `CREATE OR REPLACE VIEW "batch__repaired"` (สังเกต: `view_sql` ยังเรียก `Transform::inverse_expr` ที่ใช้ `CAST` ไม่ใช่ `TRY_CAST` ตามที่ระบุใน `dcert/README.md` และ `DECISIONS.md` D-12 เพื่อไม่ให้ Hash ของไฟล์ที่แช่แข็งเปลี่ยน)

---

### ไฟล์ที่ 7: `dc-gen/src/lib.rs` และ `dc-cli/src/e2a/`
* **`dc-gen`:** ตัวจำลองตารางร้านค้าปลีก `E0` ใน Rust (สร้างตัวเลขสุ่มด้วย `xoshiro256**` + Box-Muller ไม่พึ่งไลบรารีภายนอก) พร้อมฟังก์ชันฉีด Drift `D0`–`D9`, `H1`, `H2`, `O1`–`O4`
* **`dc-cli/src/e2a/arms.rs`:** มีฟังก์ชัน **`wrong_v2()`** ที่เป็นหัวใจของ Scorer v2 ใน E2-A — ตรวจทั้ง column-level exact `DECIMAL(24,6)` diff, query diff, และ half-repaired swap (`unit.len() > 1` ที่ซ่อมไม่ครบทุกตัว)

---

## 5.4 ลองรันด้วยตัวเอง (ถ้าอยากลองทดสอบ)

```bash
cd dcert

# 1. รัน Test ทั้ง workspace (ใช้ Release mode จะได้คอมไพล์ DuckDB รอบเดียว)
# หมายเหตุ: Build ครั้งแรกใช้เวลา ~17 นาทีบน 2 cores เพราะคอมไพล์ DuckDB; ครั้งต่อไป 1-2 นาที
cargo test --release

# 2. สร้างไฟล์โปรแกรม dcert
cargo build --release

# 3. รันตัวอย่างเล็กๆ ใน examples/ (400 แถว)
./target/release/dcert check-a --old examples/tiny_old.csv --new examples/tiny_new.parquet --key id --out out/verdict.json
```
ผลลัพธ์ที่ได้ควรเป็น Exit Code `20` (`3 PASS, 1 REPAIR, 1 REFUSE`):
* `price`: `REPAIR` (`price <- price via scale 10^2`) + สร้าง `out/repair.sql`
* `weight`: `REFUSE NON_VOCABULARY_FIT` (`affine x*93/100 + 0`)
* `id`, `qty`, `last_modified_t`: `PASS`

> **ไปต่อบทที่ 6:** อ่านโค้ดเป็นแล้ว มาเตรียมรับมือคำถามโหดๆ ของอาจารย์และกรรมการสอบจบ + โครงสร้างเล่มวิทยานิพนธ์ + พจนานุกรมศัพท์เฉพาะครบชุดใน [06_THESIS_DEFENSE_QA.md](file:///d:/kmitl/Thesis/schema-drift-main/schema-drift-main/docs/handbook_th/06_THESIS_DEFENSE_QA.md)
