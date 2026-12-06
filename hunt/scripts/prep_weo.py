import csv,sys
base='/home/user/research/lines/SCHEMA-DRIFT/hunt/'
for tag,fn in [('oct2018','WEOOct2018all.xls'),('oct2019','WEOOct2019all.xls')]:
    raw=open(base+'dl/weo/'+fn,encoding='latin-1').read().splitlines()
    rd=csv.reader(raw,delimiter='\t'); h=next(rd)
    rows=[]
    for r in rd:
        if len(r)<len(h)-1 or not r[0].strip().isdigit(): continue
        r=r+['']*(len(h)-len(r)); rows.append(r)
    keep=[i for i,c in enumerate(h) if c not in ('Subject Notes','Country/Series-specific Notes')]
    # year cols only up to 2023 present in both; header names
    with open(base+f'derived/weo_{tag}.csv','w',newline='') as f:
        w=csv.writer(f); w.writerow(['key']+[h[i] for i in keep])
        for r in rows:
            vals=[]
            for i in keep:
                v=r[i].strip().replace(',','')
                vals.append('' if v in ('n/a','--','') else v)
            w.writerow([r[1]+'|'+r[2]]+vals)
    print(tag,len(rows),len(keep))
