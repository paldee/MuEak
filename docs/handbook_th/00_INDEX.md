# คู่มือฉบับสมบูรณ์โปรเจคจบ: SCHEMA-DRIFT (`dcert` / `dcert-A`)

> **อ่านจบชุดนี้ = เข้าใจโปรเจคทั้งหมด 100% โดยไม่ต้องเปิดไฟล์อื่นสลับไปมา**
> เนื้อหาทั้งหมดในชุดคู่มือนี้ถูกเรียบเรียงและตรวจสอบตรงจากโค้ด Rust, สคริปต์ Python, บันทึกผลการทดลอง, และรายงานตรวจสอบงานวิจัยจริงใน Repository นี้ (ข้อมูล ณ สถานะล่าสุดหลัง E2-A, MEAS-A และ Gemini Blind Adjudication 305/305)

---

## สรุป 1 นาที: โปรเจคนี้คืออะไร?

* **ปัญหา:** ตารางข้อมูลที่ส่งมาจากต้นทางมักเกิด **Silent Representation / Semantic Drift** (เช่น เปลี่ยนชื่อ `price` เป็น `unit_price` แล้วปล่อยช่องเก่าเป็น `NULL`, เปลี่ยนหน่วยบาทเป็นสตางค์ `×100`, เปลี่ยนปี ค.ศ. เป็น พ.ศ. `+543`, สลับคอลัมน์ `width`/`height`, หรือเปลี่ยนนิยาม `gross → net ×0.93`) เครื่องมือตรวจคุณภาพข้อมูลทั่วไป (Great Expectations, dbt tests, Soda) มัก **"ผ่านแบบเงียบๆ" (Silent Pass)** หรือ **"แจ้งเตือนมั่ว" (False Alarm)** เมื่อธุรกิจโตจริง
* **หลักการ:** ใช้ **"Witnesses (แถวพยาน)"** — แถวของสิ่งเดียวกันในโลกจริงที่ส่งซ้ำในรุ่นเก่าและรุ่นใหม่ (Join ด้วย Key) เพื่อตัดตัวแปรกวนทางธุรกิจออก แล้วค้นหาการแปลงค่าในชุด Algebra ที่กำหนดด้วยคณิตศาสตร์แบบแม่นยำ (`i128` micro-units)
* **ทางแก้ (`dcert-A`):** เปลี่ยนจากแนวคิดเดิม (`dcert` E1 ที่กักกันมั่ว 95% บนข้อมูลจริง) มาเป็นปรัชญา **"Safe-by-default Repair with Named Refusals"** — ซ่อมอัตโนมัติ (สร้าง SQL View โดยไม่แก้ไฟล์ดิบ) เฉพาะเมื่อสมมติฐานอยู่ใน Vocabulary และชนะคู่แข่งขาดลอยบน Distinguishing rows ($D$) หากกำกวมหรืออันตรายให้ **ปฏิเสธพร้อมระบุ 1 ใน 9 สาเหตุ** และมีระบบ **Audit** ตรวจสอบค่าที่เปลี่ยนโดยไม่ขยับ Edit clock
* **ผลลัพธ์สำคัญ:** บน Open Food Facts (Holdout `H → h0` + Drift ที่ฉีด), `dcert-A` ทำ **0 wrong repairs ใน 1,631 episodes (`PASS-A`)**, ป้องกัน `×0.93` ได้ 100%, ป้องกันเคสสลับคอลัมน์ศูนย์เยอะได้ทั้งหมด (แลกกับ Coverage ที่ลดลงบน Frontier: `A5 Fired`), พร้อมผลลบที่ซื่อสัตย์จาก E1 และ MEAS-A

---

## สารบัญชุดคู่มือ (แนะนำให้อ่านเรียงบทที่ 1 → 6)

1. **[บทที่ 1: ปัญหาคืออะไร? และทำไมเครื่องมือตรวจข้อมูลเดิมถึงเอาไม่อยู่](file:///d:/kmitl/Thesis/schema-drift-main/schema-drift-main/docs/handbook_th/01_PROBLEM_AND_E0.md)**
   * ปูพื้นฐาน Data Pipeline, `Schema` vs `Semantics`, Loud vs Silent Failure
   * Drift 9 ชนิด (`D1`–`D9`) + Hard Negatives (`H1`, `H2`)
   * เจาะลึกผลทดลอง **E0** (ทำไม GE, dbt, Soda, Pandera ถึงพลาด) และปัญหา **Confounder**
2. **[บทที่ 2: หลักการแก้ปัญหา, ดีไซน์ A/B/C และคณิตศาสตร์เบื้องหลัง](file:///d:/kmitl/Thesis/schema-drift-main/schema-drift-main/docs/handbook_th/02_PRINCIPLES_AND_MATH.md)**
   * เปรียบเทียบ Design **A** (Witnesses), **B** (Marginals), **C** (Cross-column Invariants) และ **Identifiability Map**
   * Transform Algebra ($G$), วิวัฒนาการจาก `dcert` (E1) → `dcert-A` (E2-A) และ 9 คลาสปฏิเสธ
   * คณิตศาสตร์ Micro-units (`i128`), Distinguishing-Set Test ($D$), Clopper-Pearson, พร้อม **ตัวอย่างไล่เลขจริงทีละขั้น** (`tiny_old/new` และ `trans_fat/vitamin_d`)
3. **[บทที่ 3: ลำดับเหตุการณ์ทั้งหมดและการทดลองจริง](file:///d:/kmitl/Thesis/schema-drift-main/schema-drift-main/docs/handbook_th/03_TIMELINE_AND_EXPERIMENTS.md)**
   * ไทม์ไลน์ตั้งแต่ Day 1: Phase 0 → M0/M1 (`200/200`) → E1 (`STOP`, `157/165`) → Hunt 1 วัน (`ror_types_funder`, `i64` overflow) → E2-A (`PASS-A`, Frontier `1,014` episodes, `A5 Fired`, Deviations `E2A-D1/D2`) → MEAS-A (`KILLED-M1-anecdote`) → Gemini Blind Adjudication (`305/305`)
4. **[บทที่ 4: งานวิจัยของคนอื่นที่ต้องรู้ — เขาทำอะไร หลักการยังไง และตัวไหนต้องอ่านลึก](file:///d:/kmitl/Thesis/schema-drift-main/schema-drift-main/docs/handbook_th/04_LITERATURE_REVIEW.md)**
   * จัดลำดับ Tier 1–3 ว่าเรื่องไหน "ต้องรู้ไส้ใน", เรื่องไหน "รู้แค่แกนพอ" + เจาะลึกวิธีทำงานของ *Affidavit*, *Explain-Da-V*, *AegisFlow*, *AVH*, *TDE*, *Valentine*, *2407.09885*, *PRISM/Hecataeus*, *Eshun et al.*, *Data-Diff*, *Quasi-inverses*, *RTS/ODIN/LTT*
   * สถานะช่องว่าง G1–G12, เปเปอร์ต้นฉบับ 3 ตัวที่ควรเปิดอ่าน, และ **ตารางเช็กลิสต์: สิ่งที่พูดได้ vs ห้ามพลาดไปเคลม**
5. **[บทที่ 5: คู่มืออ่านโค้ด Rust แบบจับมือทำ](file:///d:/kmitl/Thesis/schema-drift-main/schema-drift-main/docs/handbook_th/05_CODE_WALKTHROUGH.md)**
   * ปูพื้นฐาน Rust 6 เรื่องสำหรับมือใหม่ (`Crate`, `struct`, `enum`, `Option`, `Result`/`?`, `match`)
   * ผังการไหลของข้อมูล End-to-End และแกะโค้ดจริงของ `dc-core`, `dc-io`, `dc-engine` (`fit.rs`, `dcert_a.rs`, `audit.rs`, `replay.rs`, `pipeline.rs`), `dc-gen`, `dc-cli` + วิธีรันทดสอบ
6. **[บทที่ 6: เตรียมสอบจบ (Defense Q&A), โครงสร้างเล่ม และ Glossary](file:///d:/kmitl/Thesis/schema-drift-main/schema-drift-main/docs/handbook_th/06_THESIS_DEFENSE_QA.md)**
   * 7 คำถามยอดฮิตจากกรรมการสอบจบพร้อมแนวตอบที่ตรงไปตรงมา
   * โครงสร้างเล่มวิทยานิพนธ์ 8 บท และพจนานุกรมศัพท์เฉพาะฉบับสมบูรณ์
