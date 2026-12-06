import os, json, warnings; warnings.filterwarnings("ignore")
import pandera.pandas as pa
from common import *
base = load_pdf("base"); schema = pa.infer_schema(base)
open(os.path.join(RES, "pandera_inferred_schema.yaml"), "w").write(schema.to_yaml())
out = {}
for scn in SCEN:
    df = load_pdf(scn); key = f"{scn}|pandera-S2a"
    try:
        schema.validate(df, lazy=True); out[key] = [{"check": "__all__", "status": "pass", "detail": ""}]
    except pa.errors.SchemaErrors as e:
        fc = e.failure_cases
        out[key] = [{"check": f"{r.column}:{r.check}", "status": "fail", "detail": str(r.failure_case)[:80]} for r in fc.drop_duplicates(["column", "check"]).itertuples()]
    except Exception as e:
        out[key] = [{"check": "__suite__", "status": "error", "detail": repr(e)[:300]}]
    print(scn, {c["status"] for c in out[key]})
json.dump(out, open(os.path.join(RES, "raw_pandera.json"), "w"), indent=1, default=str)
