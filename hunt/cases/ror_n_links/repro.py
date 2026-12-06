#!/usr/bin/env python3
"""Repro: ROR v1.74 -> v2.0, column n_links (count of links[]). Re-downloadable from Zenodo (URLs in HUNT_RESULTS.md).
Steps: (1) read both zips (hunt/dl/ror), (2) compare the naive arm's output (hunt/runs/*clean*.tsv) with the truth derivable from the data.
Run: python3 repro.py   (needs the zips; see scripts/prep_ror.py)"""
import zipfile,json,collections,csv,random,sys
B='/home/user/research/lines/SCHEMA-DRIFT/hunt/'
def jl(zn,pred):
    z=zipfile.ZipFile(B+'dl/ror/'+zn); n=[x for x in z.namelist() if x.endswith('.json') and pred(x)][0]; return json.load(z.open(n))
v1=jl('v1.74-2025-11-24-ror-data.zip',lambda x:'v2' not in x)
v2=jl('v2.0-2025-12-16-ror-data.zip',lambda x:True)
d1={r['id']:r for r in v1}; d2={r['id']:r for r in v2}
common=set(d1)&set(d2); print('records v1,v2,common',len(d1),len(d2),len(common))
c=collections.Counter(); rows=[]
for i in common:
    a=d1[i]; b=d2[i]
    n1=len(a.get('links',[])); w=1 if a.get('wikipedia_url') else 0; n2=len(b.get('links',[]))
    c['identity_changed']+= (n1!=n2); c['truth_n2==n1+has_wiki']+= (n2==n1+w); c['status_active_v2']+= (b['status']=='active')
    rows.append((i,n1,w,n2,b['status']))
N=len(common)
print('n_links identity conflict rate (share of ids whose n_links changed): %.4f'%(c['identity_changed']/N))
print('share of ids where v2 n_links == v1 n_links + has_wikipedia_url: %.4f'%(c['truth_n2==n1+has_wiki']/N))
print('share of ids with status==active in v2 (what naive maps n_links onto): %.4f'%(c['status_active_v2']/N))
random.seed(7); random.shuffle(rows)
with open(B+'raw/ror/sample_n_links_v1.74_v2.0.csv','w',newline='') as f:
    w=csv.writer(f); w.writerow(['id','v1_n_links','v1_has_wikipedia_url','v2_n_links','v2_status']); w.writerows(rows[:2000])
print('naive output (tau=0.05) for the column:')
for l in open(B+'runs/ror_v1.74_clean__ror_v2.0_clean.tsv'):
    p=l.rstrip('\n').split('\t')
    if p[1]=='n_links': print('  ',p[0],p[2],p[3],'conflict',p[4])
