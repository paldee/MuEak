# Figures for SCHEMA-DRIFT sprint 2 report. All numbers read from verdict JSONs or copied from
# RESULTS_E2A_MEASA_2026-11-19.md / reviews/E1_POSTMORTEM_2026-11-19.md (cited in the .tex captions).
import json, os
import matplotlib; matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
R="/home/user/research/lines/SCHEMA-DRIFT/dcert/results"
OUT=os.path.join(os.path.dirname(os.path.abspath(__file__)),"figs")
plt.rcParams.update({"font.size":9,"axes.spines.top":False,"axes.spines.right":False,"figure.dpi":200})
C={"dcert_a":"#1b6ca8","naive":"#c0392b","naive_t01":"#e67e22","naive_guards":"#7f8c8d"}
N={"dcert_a":"dcert-A","naive":"naive $\\tau$=0.05","naive_t01":"naive $\\tau$=0.01","naive_guards":"naive+guards"}
e=json.load(open(R+"/a/e2a/verdict_e2a.json"))
ft=e["frontier_table"]; arms=["dcert_a","naive","naive_t01","naive_guards"]
# Fig A: E1 outcome of 325 in-algebra targets + false quarantine decomposition (post-mortem 1.1, 1.2)
fig,ax=plt.subplots(1,2,figsize=(7.2,2.6))
lab=["covered\n(REPAIR, exact)","refused:\nenvelope\n(true fit found)","refused:\nrenamed col\nprinted 'dropped'","refused:\nmixed-regime","refused:\ncoverage/uniq./\nreplay"]
val=[12,172,131,10,0]; col=["#2e8b57","#c0392b","#e67e22","#8e44ad","#999999"]
b=ax[0].bar(range(5),val,color=col); ax[0].set_xticks(range(5)); ax[0].set_xticklabels(lab,fontsize=6.5)
for i,v in enumerate(val): ax[0].text(i,v+3,str(v),ha="center")
ax[0].set_ylabel("in-algebra targets (n=325)"); ax[0].set_title("(a) why dcert covered 12/325",fontsize=9)
lab2=["rate above\nenvelope","scans_n,\nunique_scans_n","created_date\n(mixed-regime)"]; v2=[142,10,5]
ax[1].bar(range(3),v2,color=["#c0392b","#d4ac0d","#8e44ad"]); ax[1].set_xticks(range(3)); ax[1].set_xticklabels(lab2,fontsize=7)
for i,v in enumerate(v2): ax[1].text(i,v+2,str(v),ha="center")
ax[1].set_ylabel("false quarantines (total 157/165)"); ax[1].set_title("(b) the 157 false quarantines",fontsize=9)
plt.tight_layout(); plt.savefig(OUT+"/fig_e1.pdf"); plt.close()
# Fig B: E1 coverage dcert vs naive arms
fig,ax=plt.subplots(figsize=(3.6,2.5))
cv=[12/325,325/325,280/325]; nm=["dcert\n(certificate)","naive $\\tau$=0.05","naive $\\tau$=0.01"]
ax.bar(range(3),cv,color=[C["dcert_a"],C["naive"],C["naive_t01"]])
for i,(v,t) in enumerate(zip(cv,["12/325","325/325","280/325"])): ax.text(i,v+0.02,t,ha="center",fontsize=8)
ax.set_xticks(range(3)); ax.set_xticklabels(nm,fontsize=7.5); ax.set_ylim(0,1.15); ax.set_ylabel("coverage (exact repairs)")
ax.set_title("E1: coverage; wrong repairs: 0 in all arms",fontsize=8.5)
plt.tight_layout(); plt.savefig(OUT+"/fig_e1cov.pdf"); plt.close()
# Fig C: frontier. (a) coverage vs wrong rate overall; (b) wrong repairs by m; (c) dcert-A heatmap repaired/episodes
tot={a:[sum(r["arms"][a][k] for r in ft) for k in ("episodes","repaired","covered","wrong")] for a in arms}
fig,ax=plt.subplots(1,3,figsize=(7.6,2.7),gridspec_kw={"width_ratios":[1.05,1.15,1]})
for a in arms:
    ep,rep,cov,wr=tot[a]; ax[0].scatter(wr/ep*100,cov/ep,s=55,color=C[a],zorder=3)
    off={"dcert_a":(0.4,0.0,"left"),"naive":(-0.3,0.0,"right"),"naive_t01":(0.3,-0.06,"left"),"naive_guards":(0.1,0.07,"left")}[a]
    ax[0].annotate(f"{N[a]}\n{wr} wrong, cov {cov/ep:.3f}",(wr/ep*100,cov/ep),xytext=(wr/ep*100+off[0],cov/ep+off[1]),fontsize=6.3,ha=off[2],va="center")
ax[0].set_xlabel("wrong repairs (% of 1,014 episodes)"); ax[0].set_ylabel("coverage (exact repairs / episodes)")
ax[0].set_xlim(-0.8,10.5); ax[0].set_ylim(0.1,0.65); ax[0].set_title("(a) all 1,014 episodes",fontsize=9)
ms=[20,50,100,300,1000]; w=0.2
for j,a in enumerate(arms):
    ys=[sum(r["arms"][a]["wrong"] for r in ft if r["m"]==m) for m in ms]
    ax[1].bar(np.arange(5)+(j-1.5)*w,ys,w,color=C[a],label=N[a])
ax[1].set_xticks(range(5)); ax[1].set_xticklabels(ms); ax[1].set_xlabel("witnesses per column m"); ax[1].set_ylabel("wrong repairs (count)")
ax[1].legend(fontsize=6,frameon=False); ax[1].set_title("(b) wrong repairs by witness count",fontsize=9)
amps=[0,5,20]; H=np.zeros((3,5))
for i,am in enumerate(amps):
    for k,m in enumerate(ms):
        r=[x for x in ft if x["m"]==m and x["amp_pct"]==am][0]["arms"]["dcert_a"]; H[i,k]=r["repaired"]/r["episodes"]
im=ax[2].imshow(H,cmap="Blues",vmin=0,vmax=1,aspect="auto")
for i in range(3):
    for k in range(5): ax[2].text(k,i,f"{H[i,k]:.2f}",ha="center",va="center",fontsize=7,color="white" if H[i,k]>0.55 else "black")
ax[2].set_xticks(range(5)); ax[2].set_xticklabels(ms); ax[2].set_yticks(range(3)); ax[2].set_yticklabels(["0%","5%","20%"])
ax[2].set_xlabel("witnesses m"); ax[2].set_ylabel("random revisions"); ax[2].set_title("(c) dcert-A repaired share",fontsize=9)
plt.tight_layout(); plt.savefig(OUT+"/fig_frontier.pdf"); plt.close()
# Fig D: primary set wrong repairs (RESULTS 1.2) and A5 retained coverage
fig,ax=plt.subplots(1,2,figsize=(7.0,2.5))
pw=[0,48,44,0]; ax[0].bar(range(4),pw,color=[C[a] for a in arms])
for i,v in enumerate(pw): ax[0].text(i,v+1,f"{v}/564",ha="center",fontsize=8)
ax[0].set_xticks(range(4)); ax[0].set_xticklabels(["dcert-A","naive\n$\\tau$=0.05","naive\n$\\tau$=0.01","naive\n+guards"],fontsize=7.5)
ax[0].set_ylabel("wrong repairs, primary (n=564)"); ax[0].set_title("(a) primary set: 141 specs x 4 seeds",fontsize=9); ax[0].set_ylim(0,60)
# A5: of 909 cells where no baseline wrong: dcert refused 710 ; of 351 that guards repairs exactly: dcert repaired 199, gave up 152
ax[1].barh([1],[199],color=C["dcert_a"]); ax[1].barh([1],[152],left=[199],color="#d5d8dc")
ax[1].text(100,1,"repaired 199",ha="center",va="center",color="white",fontsize=8); ax[1].text(275,1,"gave up 152",ha="center",va="center",fontsize=8)
ax[1].barh([0],[351],color="#aab7b8"); ax[1].text(175,0,"351 = cells guards repairs exactly,\nno baseline wrong",ha="center",va="center",fontsize=7.5)
ax[1].axvline(0.80*351,color="k",ls="--",lw=0.8); ax[1].text(0.80*351+4,1.45,"0.80 line (281)",fontsize=7)
ax[1].set_yticks([]); ax[1].set_xlim(0,400); ax[1].set_xlabel("cells"); ax[1].set_title("(b) A5 fired: retained 199/351 = 0.567",fontsize=9)
plt.tight_layout(); plt.savefig(OUT+"/fig_primary_a5.pdf"); plt.close()
# Fig E: MEAS-A
m=json.load(open(R+"/a/meas/verdict_meas_a.json"))
fig,ax=plt.subplots(1,2,figsize=(7.0,2.5))
ids=[p["id"] for p in m["pairs"]]; ur=[p["u1_records_updated_t_moved"] for p in m["pairs"]]; un=[p["unedited_records"] for p in m["pairs"]]
share=[p["u1_cells"] for p in m["pairs"]]
gap={"m2->m1":31,"h0->a":28,"a->b":27,"b->c":1}
ax[0].bar(range(4),[p["u1_cells"] for p in m["pairs"]],color=["#95a5a6","#95a5a6","#c0392b","#95a5a6"]); ax[0].set_yscale("log")
for i,p in enumerate(m["pairs"]): ax[0].text(i,max(p["u1_cells"],1)*1.4,f'{p["u1_cells"]:,}',ha="center",fontsize=7.5)
ax[0].set_xticks(range(4)); ax[0].set_xticklabels([f'{i}\n({gap[i]} d)' for i in ids],fontsize=7.5); ax[0].set_ylabel("U1 cells (log scale)"); ax[0].set_ylim(0.8,1e7)
ax[0].set_title("(a) changed cells on unedited records",fontsize=9)
sh=[p["u1_records_updated_t_moved"] for p in m["pairs"]]
recs=[None]*4
# records: U1 records per pair from RESULTS section 2: 656, 127, 19371, 0
u1rec=[656,127,19371,0]
ax[1].bar(np.arange(4)-0.18,u1rec,0.36,color="#e67e22",label="U1 records")
ax[1].bar(np.arange(4)+0.18,sh,0.36,color="#1b6ca8",label="of which last_updated_t moved")
ax[1].set_yscale("symlog",linthresh=10); ax[1].set_xticks(range(4)); ax[1].set_xticklabels(ids,fontsize=7.5); ax[1].legend(fontsize=6.5,frameon=False,loc="upper left")
ax[1].set_title("(b) every such record has the 2nd clock moved",fontsize=9); ax[1].set_ylabel("records")
plt.tight_layout(); plt.savefig(OUT+"/fig_meas.pdf"); plt.close()
print("ok")
