import duckdb,sys,glob,os
base='/home/user/research/lines/SCHEMA-DRIFT/hunt/dl/fdc'
out='/home/user/research/lines/SCHEMA-DRIFT/hunt/derived'
con=duckdb.connect()
for d in ['2024-04-18','2024-10-31','2025-04-24','2025-12-18']:
    p=f'{base}/x_FoodData_Central_foundation_food_csv_{d}/FoodData_Central_foundation_food_csv_{d}'
    con.execute(f"create or replace table fn as select * from read_csv_auto('{p}/food_nutrient.csv',all_varchar=true)")
    con.execute(f"create or replace table nu as select * from read_csv_auto('{p}/nutrient.csv',all_varchar=true)")
    rows=con.execute("select fn.fdc_id, coalesce(nu.name,'')||' ('||coalesce(nu.unit_name,'')||') #'||coalesce(nu.nutrient_nbr,nu.id) as c, avg(try_cast(fn.amount as double)) a from fn join nu on fn.nutrient_id=nu.id group by 1,2").fetchall()
    cols=sorted({r[1] for r in rows}); import collections
    w=collections.defaultdict(dict)
    for i,c,a in rows: w[i][c]=a
    # keep columns with >=50 non-null
    cnt=collections.Counter(c for i in w for c in w[i])
    cols=[c for c in cols if cnt[c]>=50]
    import csv
    with open(f'{out}/fdc_{d}.csv','w',newline='') as f:
        wr=csv.writer(f); wr.writerow(['fdc_id']+cols)
        for i in sorted(w,key=int): wr.writerow([i]+['' if c not in w[i] or w[i][c] is None else repr(w[i][c]) for c in cols])
    print(d,len(w),len(cols))
