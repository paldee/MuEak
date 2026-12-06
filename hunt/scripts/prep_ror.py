import zipfile,json,csv,sys,io
base='/home/user/research/lines/SCHEMA-DRIFT/hunt/'
def load(z):
    zf=zipfile.ZipFile(z)
    n=[n for n in zf.namelist() if n.endswith('.json') and 'schema_v2' not in n and not n.startswith('__')]
    n=sorted(n,key=lambda s:('v2' in s))  # prefer v1 file first for v1 zips
    return zf,n
def flat(r):
    o={'id':r['id'],'status':r.get('status'),'established':r.get('established')}
    if 'names' in r:  # v2
        nm=r['names']
        disp=[x['value'] for x in nm if 'ror_display' in x['types']]
        o['name']=disp[0] if disp else None
        o['n_aliases']=sum('alias' in x['types'] for x in nm); o['n_acronyms']=sum('acronym' in x['types'] for x in nm); o['n_labels']=sum('label' in x['types'] for x in nm)
        o['types']='|'.join(sorted(r.get('types',[])))
        L=r.get('locations') or [{}]
        g=L[0].get('geonames_details',{})
        o['lat']=g.get('lat'); o['lng']=g.get('lng'); o['country_code']=g.get('country_code'); o['geonames_id']=L[0].get('geonames_id')
        o['n_links']=len(r.get('links',[])); o['n_relationships']=len(r.get('relationships',[]))
        o['n_external_ids']=len(r.get('external_ids',[]))
        o['last_modified']=r.get('admin',{}).get('last_modified',{}).get('date')
    else:
        o['name']=r.get('name'); o['n_aliases']=len(r.get('aliases',[])); o['n_acronyms']=len(r.get('acronyms',[])); o['n_labels']=len(r.get('labels',[]))
        o['types']='|'.join(sorted(r.get('types',[])))
        a=(r.get('addresses') or [{}])[0]
        o['lat']=a.get('lat'); o['lng']=a.get('lng'); o['country_code']=(r.get('country') or {}).get('country_code'); o['geonames_id']=(a.get('geonames_city') or {}).get('id')
        o['n_links']=len(r.get('links',[])); o['n_relationships']=len(r.get('relationships',[]))
        o['n_external_ids']=len(r.get('external_ids',{}))
        o['last_modified']=None
    return o
for tag,zn in [('v1.73','v1.73-2025-10-28-ror-data.zip'),('v1.74','v1.74-2025-11-24-ror-data.zip'),('v2.0','v2.0-2025-12-16-ror-data.zip')]:
    zf=zipfile.ZipFile(base+'dl/ror/'+zn)
    names=[n for n in zf.namelist() if n.endswith('.json')]
    print(tag,names)
    # for v2.0 zip, use the v2 file; for v1 use plain
    if tag=='v2.0': n=names[0]
    else: n=[x for x in names if '_schema_v2' not in x][0]
    data=json.load(zf.open(n)); print(tag,n,len(data))
    cols=['id','name','status','established','types','lat','lng','country_code','geonames_id','n_aliases','n_acronyms','n_labels','n_links','n_relationships','n_external_ids','last_modified']
    with open(base+f'derived/ror_{tag}.csv','w',newline='') as f:
        w=csv.DictWriter(f,cols); w.writeheader()
        for r in data: w.writerow(flat(r))
