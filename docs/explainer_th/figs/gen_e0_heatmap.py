#!/usr/bin/env python3
"""Generate figs/e0_heatmap.tex (TikZ) from e0/RESULTS_TABLES.md (first matrix only). No numbers typed by hand."""
import re, pathlib
src = pathlib.Path(__file__).resolve().parents[3] / "e0" / "RESULTS_TABLES.md"
lines = src.read_text().splitlines()
hdr = [c.strip() for c in lines[0].strip("|").split("|")]
rows = []
for ln in lines[2:]:
    if not ln.startswith("|"): break
    rows.append([c.strip() for c in ln.strip("|").split("|")])
suites = hdr[3:]  # GE-S1 ... GE-S2b
names = {"D0_clean":"D0 ข้อมูลปกติ (control)","D1_rename":"D1 rename","D2_unit_satang":"D2 บาท$\\to$สตางค์",
 "D3_ce_to_be":"D3 ค.ศ.$\\to$พ.ศ.","D4_status_remap":"D4 recode สถานะ","D5_null_sentinel":"D5 NULL$\\to$-1/N/A",
 "D6_swap_wh":"D6 สลับ w/h","D7_drop_coupon":"D7 ลบคอลัมน์","D8_rename_unit":"D8 rename+หน่วย",
 "D9_gross_to_net":"D9 gross$\\to$net","H1_price_up8":"H1 ราคาขึ้นจริง +8\\%","H2_volume_up30":"H2 ยอดขายโต +30\\%"}
cw, ch, x0 = 1.05, 0.50, 3.9
out = ["\\begin{tikzpicture}[font=\\scriptsize]"]
for j, s in enumerate(suites):
    out.append(f"\\node[anchor=south,rotate=0] at ({x0+j*cw+cw/2},0.05) {{{s.replace('pandera-S2a','pandera').replace('GE-S2b','GE-prof')}}};")
out.append(f"\\node[anchor=south] at ({x0+len(suites)*cw+1.4},0.05) {{aggregate ผิด}};")
for i, r in enumerate(rows):
    sc, agg = r[0], r[1]
    y = -(i+0.5)*ch
    hard = sc.startswith("H")
    out.append(f"\\node[anchor=east] at ({x0-0.1},{y}) {{{names[sc]}}};")
    for j, v in enumerate(r[3:]):
        if v == "pass": col = "okc" if (hard or sc=="D0_clean") else "bad"; t = "pass"
        elif v == "FAIL": col = "falarm" if hard else "caught"; t = "FAIL"
        else: col = "errc"; t = "ERR"
        out.append(f"\\fill[{col}] ({x0+j*cw+0.03},{y-ch/2+0.03}) rectangle ({x0+(j+1)*cw-0.03},{y+ch/2-0.03});")
        out.append(f"\\node at ({x0+j*cw+cw/2},{y}) {{{t}}};")
    a = agg.split("/")[0].strip().replace("%","\\%")
    out.append(f"\\node[anchor=west] at ({x0+len(suites)*cw+0.2},{y}) {{{a}}};")
# group braces
for lab,(a,b) in {"typical (S1)":(0,3),"careful (S3)":(3,6),"profiler":(6,8)}.items():
    out.append(f"\\draw[decorate,decoration={{brace,amplitude=3pt}}] ({x0+a*cw+0.05},0.62) -- ({x0+b*cw-0.05},0.62) node[midway,above=3pt] {{{lab}}};")
out.append("\\end{tikzpicture}")
(pathlib.Path(__file__).parent / "e0_heatmap.tex").write_text("\n".join(out))
print("ok", len(rows), suites)
