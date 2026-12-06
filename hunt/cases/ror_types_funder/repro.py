#!/usr/bin/env python3
"""Repro: ROR schema-v2 CSV, release v1.45.1 (2024-04-18) -> v1.45.2 (2024-04-29), column `types`.
Inputs: the two Zenodo zips (hunt/dl/ror; URLs in CASE.md), extracted *_schema_v2.csv into hunt/dl/ror/z/.
Compares the frozen naive arm's output (hunt/runs/ror_v2csv_v1.45.1__v1.45.2.tsv) with what the release note says happened."""
import pandas as pd
B='/home/user/research/lines/SCHEMA-DRIFT/hunt/'
A=pd.read_csv(B+'dl/ror/z/v1.45.1-2024-04-18-ror-data_schema_v2.csv',dtype=str)
C=pd.read_csv(B+'dl/ror/z/v1.45.2-2024-04-29-ror-data_schema_v2.csv',dtype=str)
m=A[['id','types','ror_display_lang','external_ids.type.fundref.all']].merge(C[['id','types','ror_display_lang']],on='id',suffixes=('_old','_new'))
N=len(m); print('common ids',N)
ch=m.types_old.fillna('')!=m.types_new.fillna('')
print('identity conflict on types (share of ids whose types changed): %.4f (release note: 16,930 metadata updates of 109,141 = %.4f)'%(ch.mean(),16930/109141))
def S(x): return set(x.split('; ')) if isinstance(x,str) else set()
add=m[ch].apply(lambda r:S(r.types_new)==S(r.types_old)|{'funder'},axis=1)
print('changed ids where new types == old types + {funder}: %d of %d (%.4f)'%(add.sum(),ch.sum(),add.mean()))
fr=m[ch]['external_ids.type.fundref.all'].notna().mean(); print('changed ids that carry a FundRef id (release note: Funder added to records with Funder IDs): %.4f'%fr)
print('new ror_display_lang distribution (what naive maps types onto):'); print((m.ror_display_lang_new.value_counts(normalize=True).head(3)).round(4).to_string())
print('--- frozen naive arm output for column types (tau 0.05 / 0.01):')
for l in open(B+'runs/ror_v2csv_v1.45.1__v1.45.2.tsv'):
    p=l.rstrip('\n').split('\t')
    if p[1]=='types': print(p[0],p[2],'conflict',p[4],'|',p[3][:150])
