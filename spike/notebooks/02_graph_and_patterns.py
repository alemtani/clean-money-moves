# %% [markdown]
# # 02: Laundering patterns as a graph, and what one bank can see
# Nodes are accounts and edges are transactions (PRD §4.1 step 3). A **client** is an entity at one bank, i.e. all
# of that entity's accounts at that bank (accounts file `Entity ID`).

# %%
import sys; sys.path.insert(0, "..")
import pandas as pd, numpy as np, networkx as nx, matplotlib.pyplot as plt
import aml_data as d, candidates as cd, viz
pd.set_option("display.width", 200)
e = d.load_enriched(); l = pd.read_parquet(d.INTERIM / "legs.parquet")
pt = cd.pattern_txns(e)
L = e[e.is_laundering == 1]

# %% [markdown]
# ## Patterns file vs. labels
# Every listed pattern transaction matches exactly one labeled row. But **~38% of labeled transactions are in no
# listed pattern**. They're mostly Cheque, Credit Card and Cash (pattern hops are almost all ACH), and they come
# from the accounts that "place" illicit funds. About a third come from the 15 very large accounts at bank 070
# ("Oasis Thrift").

# %%
inpat = L.txn_id.isin(pt.txn_id)
print(f"labeled: {len(L):,}; in a listed pattern: {inpat.sum():,}; not in any pattern: {(~inpat).sum():,}")
pd.concat([L[inpat].payment_format.value_counts().rename("in pattern"),
           L[~inpat].payment_format.value_counts().rename("not in pattern")], axis=1).fillna(0).astype(int)

# %%
ps = pt.groupby(["pattern_id", "typology"]).agg(txns=("txn_id", "size"), first=("day", "min"), last=("day", "max")).reset_index()
ps["days"] = ps["last"] - ps["first"] + 1
ps.groupby("typology").agg(patterns=("pattern_id", "size"), median_txns=("txns", "median"),
                           median_days=("days", "median"), ends_after_day10=("last", lambda s: (s > 10).sum()))

# %% [markdown]
# ## How much of a pattern can one client or one bank see?
# Hub typologies (fan-in, fan-out, gather-scatter) put most edges on one account, so a bank holding the hub sees the
# whole pattern. Scatter-gather's source sees half. Cycle, stack, bipartite and random spread the edges out, so any
# single client sees about 1-2 transactions. Even pooling every account at the best bank barely helps.

# %%
pl = l[l.txn_id.isin(pt.txn_id)].merge(pt[["txn_id", "pattern_id", "typology"]], on="txn_id")
best_client = pl.groupby(["pattern_id", "typology", "client"]).txn_id.nunique().groupby(["pattern_id", "typology"]).max()
best_bank = pl.groupby(["pattern_id", "typology", "bank"]).txn_id.nunique().groupby(["pattern_id", "typology"]).max()
size = pt.groupby("pattern_id").size()
vis = pd.DataFrame({"best_client": best_client, "best_bank": best_bank}).reset_index()
vis["size"] = vis.pattern_id.map(size)
vis["client_share"] = vis.best_client / vis["size"]
tab = vis.groupby("typology")[["size", "best_client", "best_bank", "client_share"]].median().sort_values("client_share")
tab

# %%
fig, ax = plt.subplots(figsize=(8, 3.6))
ax.barh(tab.index, tab.client_share, color=viz.SERIES[0], height=0.6)
for i, v in enumerate(tab.client_share):
    ax.text(v + 0.01, i, f"{v:.0%}", va="center", fontsize=9, color=viz.TEXT)
ax.set_xlim(0, 1.1); ax.set_xlabel("median share of the pattern visible to its best-placed client")
ax.set_title("Hub typologies are visible from one bank; chains are not", loc="left")
fig.savefig("../figures/02_visibility_by_typology.png"); plt.show()

# %% [markdown]
# ## Multi-account launderers
# - **Within one pattern, no entity ever uses two of its own accounts.** Every account in a pattern belongs to a
#   different entity.
# - Across patterns, 134 clients (entity at a bank) have **two or more accounts touching laundering**. These are
#   natural multi-account launderers, and the PRD's "several accounts, one client" case exists in the data as-is.
# - Separately, 177 (pattern, bank) cells hold accounts of **several different entities** in the same pattern.
#   Treating those as one client would mean merging distinct entities. That's a design choice for review, not
#   something the data does.

# %%
lab = l[l.is_laundering == 1]
m = lab.groupby("client").agg(laundering_accts=("acct", "nunique"), labeled_txns=("txn_id", "nunique"))
s = pd.read_parquet(d.INTERIM / "client_stats.parquet")
m = m[m.laundering_accts > 1].join(s[["n_accts", "n_txn"]])
print("clients with >=2 accounts touching laundering:", len(m))
print("of those with a playable feed (<= 400 txns in days 1-10):", (m.n_txn <= 400).sum())

# %%
cells = pl.groupby(["pattern_id", "typology", "bank"]).agg(entities=("entity", "nunique"), visible=("txn_id", "nunique")).reset_index()
multi = cells[cells.entities > 1]
print("(pattern, bank) cells with >1 participating entity:", len(multi))
multi.typology.value_counts()

# %% [markdown]
# ## The strongest real signal: one-off counterparties
# Innocent AMLworld activity is highly **recurring**: the same counterparty and the same amount, day after day.
# Laundering hops are almost all **one-off**. Counting a client's one-off (counterparty, amount) transactions
# separates launderers from innocents better than any PRD §6 heuristic. It's the "real red flag" the game can
# teach, and it also needs to become a baseline and a decoy target.

# %%
cand = pd.read_parquet(d.INTERIM / "candidates_filtered.parquet")
inn = pd.read_parquet(d.INTERIM / "innocent.parquet")
pool = s[s.index.isin(inn.index) & s.n_txn.between(15, 400)]
fig, ax = plt.subplots(figsize=(8, 3.6))
bins = np.arange(0, 60, 2)
ax.hist(pool.oneoff_txn.clip(upper=58), bins=bins, density=True, color=viz.SERIES[0], alpha=0.85, label="innocent clients (15-400 txns)")
ax.hist(s.loc[cand.client].oneoff_txn.clip(upper=58), bins=bins, density=True, color=viz.SERIES[1], alpha=0.75, label="candidate launderers")
ax.set_xlabel("one-off (counterparty, amount) transactions, days 1-10"); ax.set_ylabel("share of clients")
ax.set_title("Launderers stand out by one-off counterparties", loc="left"); ax.legend()
fig.savefig("../figures/02_oneoff_counterparties.png"); plt.show()
print("innocent quantiles:", pool.oneoff_txn.quantile([.5, .9, .99]).to_dict())
print("candidate quantiles:", s.loc[cand.client].oneoff_txn.quantile([.1, .5, .9]).to_dict())
