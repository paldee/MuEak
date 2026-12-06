#!/usr/bin/env python3
"""Re-fetch each evidence snapshot URL and diff key fields against the saved raw snapshot.
Usage: python3 -I recheck.py   (stdlib only; generic UA; ~1 req/s)"""
import json, re, sys, time, urllib.request, urllib.parse, os
UA = "research-evidence-bot"
RAW = os.path.join(os.path.dirname(os.path.abspath(__file__)), "raw")

def get(url):
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=60) as r:
        return r.read().decode("utf-8", "replace")

def arxiv_fields(t):
    e = t.split("<entry>")[-1]
    g = lambda k: re.sub(r"\s+", " ", (re.search(r"<%s[^>]*>(.*?)</%s>" % (k, k), e, re.S) or [0, ""])[1]).strip()
    return {"title": g("title"), "published": g("published")[:10], "first_author": (re.findall(r"<name>(.*?)</name>", e) or [""])[0]}

def crossref_fields(t):
    m = json.loads(t)["message"]
    it = m["items"][0] if "items" in m else m
    return {"title": (it.get("title") or [""])[0], "year": str((it.get("issued", {}).get("date-parts") or [[None]])[0][0]),
            "container": (it.get("container-title") or [""])[0], "volume": str(it.get("volume")), "issue": str(it.get("issue"))}

def pypi_fields(t):
    d = json.loads(t); i = d["info"]
    return {"version": i["version"], "requires_python": i["requires_python"],
            "upload": d["releases"][i["version"]][0]["upload_time"][:10]}

def gh_fields(t):
    d = json.loads(t); return {"full_name": d["full_name"], "description": d["description"], "license": str(d.get("license"))}

def patent_fields(t):
    return {"title": (re.findall(r"<title>(.*?)</title>", t, re.S) or [""])[0].strip().split("\n")[0],
            "issue": (re.findall(r'DC.date" content="([0-9-]+)" scheme="issue"', t) or [""])[0],
            "filed": (re.findall(r'DC.date" content="([0-9-]+)" scheme="dateSubmitted"', t) or [""])[0]}

def nips_fields(t):
    return {"title": (re.findall(r'citation_title" content="([^"]*)"', t) or [""])[0],
            "year": (re.findall(r'citation_publication_date" content="([^"]*)"', t) or [""])[0]}

def vass_fields(t):
    return {"has_195_projects": str("195 Free Open Source Software projects" in t)}

def wiki_fields(t):
    return {"has_171_versions": str(bool(re.search(r"171\s+different", re.sub(r"<[^>]+>|\s+", " ", t))))}

# (snapshot file, url, extractor)
ARX = ["2608.01955","2512.23737","2507.13892","2308.14591","2306.02421","2407.09885","2010.07386","2111.11959","2501.10858","2505.19302","1810.11953"]
JOBS = [("arxiv_%s.xml" % i, "https://export.arxiv.org/api/query?id_list=%s" % i, arxiv_fields) for i in ARX]
JOBS += [("search/arxs_hit_%s.xml" % i, "https://export.arxiv.org/api/query?id_list=%s" % i, arxiv_fields) for i in ["2610.06971","2502.10667","2604.09163","2610.10062"]]
for n, doi in [("vass21_doi", "10.1109/icde51399.2021.00008"), ("wiki_doi", "10.5220/0001713003230332")]:
    JOBS.append(("crossref_%s.json" % n, "https://api.crossref.org/works/" + doi, crossref_fields))
for n in ["prism08","prismpp","wiki","vass21","manousis13","manousis15","hec","zhang11","av21","avh","valentine","rts","deequ"]:
    meta = open(os.path.join(RAW, "crossref_%s.meta" % n)).read()
    q = re.search(r"query.bibliographic=(.*) fetched", meta).group(1)
    JOBS.append(("crossref_%s.json" % n,
                 "https://api.crossref.org/works?" + urllib.parse.urlencode({"query.bibliographic": q, "rows": 4, "select": "title,author,issued,container-title,volume,issue,DOI,page"}),
                 crossref_fields))
JOBS += [("pypi_valentine.json", "https://pypi.org/pypi/valentine/json", pypi_fields),
         ("gh_daintiness.json", "https://api.github.com/repos/DAINTINESS-Group/Schema_Evolution_Datasets", gh_fields),
         ("patent_alt.html", "https://patents.google.com/patent/US12147395B2/en", patent_fields),
         ("rabanser_nips.html", "https://papers.nips.cc/paper_files/paper/2019/hash/846c260d715e5b854ffad5f70a516c88-Abstract.html", nips_fields),
         ("vass_icde2021_page.html", "https://www.cs.uoi.gr/~pvassil/publications/2021_ICDE/", vass_fields),
         ("search/scitepress_wiki.pdf", "https://www.scitepress.org/publishedPapers/2008/17130/pdf/index.html", wiki_fields)]

bad = 0
for fn, url, ex in JOBS:
    try:
        old = ex(open(os.path.join(RAW, fn) if not fn.startswith("search/") else os.path.join(RAW, fn), errors="replace").read())
        time.sleep(1.2)
        new = ex(get(url))
        diff = {k: (old[k], new[k]) for k in old if old[k] != new[k]}
        print(("OK    " if not diff else "DIFF  ") + fn, "" if not diff else diff)
        if "pypi" in fn: print("      current:", new)
        bad += bool(diff)
    except Exception as e:
        print("ERROR ", fn, repr(e)[:150]); bad += 1
print("done; problems:", bad)
