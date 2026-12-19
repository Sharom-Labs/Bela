"""Aggregate result-cache probe runs into markdown tables.

Each item is one process. A cache is simulated per process from the rows in
call order: a call whose key was stored before is a hit and saves that call's
own measured instructions (so the engine's existing internal caches are
already accounted for). Policies decide what is stored on a miss.
"""

from __future__ import annotations

import json
from collections import Counter, OrderedDict, defaultdict
from pathlib import Path

FN, CELL, LINE, PASS, KEY, WHY, INS, WALL, RESULT, NODES, BYTES, PT, FROM_DIFF = range(
    13
)
CORPUS = {
    "stackoverflow": "Stack Overflow",
    "stack": "Notebooks",
    "marimo": "Notebooks",
    "fricas": "Problem sets",
    "reduce": "Problem sets",
    "fungrim": "Problem sets",
    "known_good": "Problem sets",
    "sympy-tests": "SymPy tests",
    "sympy-benchmarks": "sympy_benchmarks",
}
LRU = 1000
POLICIES = [
    ("all", lambda cost, nodes: True),
    ("cost > 1M", lambda cost, nodes: cost > 1e6),
    ("cost > 10M", lambda cost, nodes: cost > 1e7),
    ("cost > 100M", lambda cost, nodes: cost > 1e8),
    ("cost > 1k x nodes", lambda cost, nodes: cost > 1e3 * max(nodes or 1, 1)),
    ("cost > 10k x nodes", lambda cost, nodes: cost > 1e4 * max(nodes or 1, 1)),
    ("cost > 100k x nodes", lambda cost, nodes: cost > 1e5 * max(nodes or 1, 1)),
    ("cost > 1M x nodes", lambda cost, nodes: cost > 1e6 * max(nodes or 1, 1)),
]
INTEGRATE = {"integrate", ".integrate"}
# Process footprint per expression-tree node, measured on this build: 37 MB
# for a 270k-node expanded polynomial (about 137 bytes per node).
BYTES_PER_NODE = 140


def jsonl(path: Path):
    if path.is_file():
        for line in path.open(encoding="utf-8"):
            if line.strip():
                yield json.loads(line)


class Cache:
    """One simulated cache in one process."""

    def __init__(self, admit, capacity=None):
        self.admit, self.capacity = admit, capacity
        self.store = OrderedDict()  # key -> (nodes, bytes)
        self.nodes = self.bytes = self.peak_nodes = self.peak_bytes = 0

    def call(self, key, cost, nodes, size):
        if key in self.store:
            self.store.move_to_end(key)
            return True
        if self.admit(cost, nodes):
            self.store[key] = (nodes or 0, size or 0)
            self.nodes += nodes or 0
            self.bytes += size or 0
            if self.capacity is not None and len(self.store) > self.capacity:
                _, (n, b) = self.store.popitem(last=False)
                self.nodes -= n
                self.bytes -= b
            self.peak_nodes = max(self.peak_nodes, self.nodes)
            self.peak_bytes = max(self.peak_bytes, self.bytes)
        return False


def fmt(n):
    if n is None:
        return "-"
    for unit, scale in (("G", 1e9), ("M", 1e6), ("k", 1e3)):
        if abs(n) >= scale:
            return f"{n / scale:.1f}{unit}"
    return f"{n:.0f}" if isinstance(n, float) else str(n)


def pct(a, b):
    if not b:
        return "-"
    v = 100 * a / b
    return f"{v:.1f}%" if v >= 1 or v == 0 else f"{v:.2f}%" if v >= 0.1 else f"{v:.3f}%"


def quantile(values, q):
    if not values:
        return "-"
    ordered = sorted(values)
    return f"{100 * ordered[min(len(ordered) - 1, int(q * len(ordered)))]:.1f}%"


def link(item):
    ident = item["id"]
    if ident.startswith("stackoverflow:"):
        post = ident.split(":", 1)[1]
        kind = "a" if post.startswith("a") else "q"
        return f"[SO {post}](https://stackoverflow.com/{kind}/{post[1:]})"
    origin = item.get("origin") or {}
    if "repo" in origin:
        return f"[{origin['repo']}/{origin['path']}](https://github.com/{origin['repo']}/blob/{origin.get('head', 'HEAD')}/{origin['path']})"
    return f"`{ident}`"


class Corpus:
    def __init__(self, name):
        self.name = name
        self.items = self.completed = self.timeouts = 0
        self.cas = [0, 0]  # per pass
        self.overhead = 0
        self.fn = defaultdict(lambda: Counter())
        self.why = Counter()
        self.why_cost = Counter()
        self.sites = defaultdict(lambda: Counter())
        self.site_item = {}
        self.summaries = {}
        self.mismatch = Counter()
        self.policy = {
            p: {"unbounded": Counter(), "lru": Counter()} for p, _ in POLICIES
        }
        self.rerun = {
            p: {"unbounded": Counter(), "lru": Counter()} for p, _ in POLICIES
        }
        self.peaks = {p: {"unbounded": [], "lru": []} for p, _ in POLICIES}
        self.item_saved = []
        self.integrate = Counter()
        self.rerun_items = self.rerun_first = 0
        self.rerun_fn = Counter()
        self.rerun_item_saved = []
        self.rerun_shares = []
        self.shared_keys = set()  # one cache shared by every process (disk-cache model)
        self.shared_saved = 0

    def add(self, item):
        self.items += 1
        self.completed += bool(item.get("completed", item.get("status") == "exited"))
        self.timeouts += item.get("status") not in ("exited",)
        rows_by_pass = defaultdict(list)
        item["cas0"] = 0
        first_cells = {c["index"] for c in item["cells"] if c.get("pass", 0) == 0}
        second = [c for c in item["cells"] if c.get("pass", 0) == 1]
        # The rerun model needs both passes whole; a stopped item counts once.
        both = (
            bool(second) and item.get("completed") and len(second) == len(first_cells)
        )
        cells = (
            item["cells"]
            if both
            else [c for c in item["cells"] if c.get("pass", 0) == 0]
        )
        if both:
            self.rerun_items += 1
            self.rerun_first += sum(
                self._cell_cas(c) for c in item["cells"] if c.get("pass", 0) == 0
            )
        for cell in cells:
            probe = cell.get("probe") or {}
            calib = probe.get("calibration", 0.0)
            overhead = probe.get("overhead", 0) + probe.get("passthrough", 0) * calib
            self.overhead += overhead
            if cell.get("cas") is not None:
                self.cas[cell.get("pass", 0)] += max(0, cell["cas"] - overhead)
                if cell.get("pass", 0) == 0:
                    item["cas0"] += max(0, cell["cas"] - overhead)
            self.summaries.update(probe.get("summaries", {}))
            for row in probe.get("rows", []):
                row = list(row)
                row[INS] = max(0, row[INS] - row[PT] * calib)
                rows_by_pass[row[PASS]].append(row)
        retention = {r["pass"]: r["own_nodes"] for r in item.get("retention", [])}
        caches = {p: (Cache(admit), Cache(admit, LRU)) for p, admit in POLICIES}
        first = {}
        saved_here = 0
        for pass_index in sorted(rows_by_pass):
            for row in rows_by_pass[pass_index]:
                self._row(item, row, pass_index, caches, first)
                if (
                    pass_index == 0
                    and row[KEY] is not None
                    and row[KEY] in first
                    and first[row[KEY]] is not row
                ):
                    saved_here += row[INS]
            if pass_index == 0:
                own = retention.get(0)
                for p, (unbounded, lru) in caches.items():
                    for label, cache in (("unbounded", unbounded), ("lru", lru)):
                        stats = self.policy[p][label]
                        stats["peak_nodes"] = max(stats["peak_nodes"], cache.peak_nodes)
                        stats["sum_peak_nodes"] += cache.peak_nodes
                        stats["sum_peak_bytes"] += cache.peak_bytes
                        stats["entries"] += len(cache.store)
                        self.peaks[p][label].append(cache.peak_nodes)
                        if own is not None:
                            stats["own_items"] += 1
                            stats["own_nodes"] += sum(
                                own.get(k, 0) for k in cache.store
                            )
                            stats["own_bytes"] += sum(
                                b * own.get(k, 0) / n
                                for k, (n, b) in cache.store.items()
                                if n
                            )
                            stats["held_nodes_known"] += cache.nodes
        self.item_saved.append((saved_here, item))
        if both:
            self.rerun_item_saved.append(item.get("rerun_saved", 0))
            second_cas = sum(self._cell_cas(c) for c in second)
            if second_cas > 1e8:  # processes with real CAS work on the rerun
                self.rerun_shares.append(item.get("rerun_saved", 0) / second_cas)

    @staticmethod
    def _cell_cas(cell):
        probe = cell.get("probe") or {}
        overhead = probe.get("overhead", 0) + probe.get("passthrough", 0) * probe.get(
            "calibration", 0.0
        )
        return max(0, (cell.get("cas") or 0) - overhead)

    def _row(self, item, row, pass_index, caches, first):
        fn, key, cost = row[FN], row[KEY], row[INS]
        stats = self.fn[fn]
        if pass_index == 0:
            stats["calls"] += 1
            stats["cost"] += cost
            if fn in INTEGRATE:
                self.integrate["calls"] += 1
                self.integrate["cost"] += cost
                if row[FROM_DIFF]:
                    self.integrate["from_diff"] += 1
                    self.integrate["from_diff_cost"] += cost
        if key is None:
            if pass_index == 0:
                stats["uncacheable"] += 1
                self.why[row[WHY]] += 1
                self.why_cost[row[WHY]] += cost
            return
        repeat = key in first
        if repeat and first[key][RESULT] != row[RESULT]:
            self.mismatch[fn] += 1
        if not repeat:
            first[key] = row
            if pass_index == 0:
                if key in self.shared_keys:
                    self.shared_saved += cost
                self.shared_keys.add(key)
        if pass_index == 0 and repeat:
            stats["repeats"] += 1
            stats["repeat_cost"] += cost
            site = (item["id"], row[CELL], row[LINE], fn)
            self.sites[site]["repeats"] += 1
            self.sites[site]["saved"] += cost
            self.sites[site].setdefault("key", key)
            self.site_item[site] = item
        if pass_index == 1 and repeat:
            self.rerun_fn[fn] += cost
            item["rerun_saved"] = item.get("rerun_saved", 0) + cost
        target = self.policy if pass_index == 0 else self.rerun
        for p, (unbounded, lru) in caches.items():
            for label, cache in (("unbounded", unbounded), ("lru", lru)):
                if cache.call(key, cost, row[NODES], row[BYTES]):
                    target[p][label]["hits"] += 1
                    target[p][label]["saved"] += cost


def render(dirs, top=12):
    corpora = {}
    commits = set()
    for d in dirs:
        meta = d / "meta.json"
        if meta.is_file():
            commits.add(json.loads(meta.read_text()).get("bela_source_commit"))
        for item in jsonl(d / "items.jsonl"):
            name = CORPUS.get(item["source"], item["source"])
            corpora.setdefault(name, Corpus(name)).add(item)
    out = [f"bela build: {', '.join(sorted(c or '?' for c in commits))}", ""]
    out += overview(corpora)
    for corpus in corpora.values():
        out += detail(corpus, top)
    return "\n".join(out)


def overview(corpora):
    lines = [
        "## Overview (single pass)",
        "",
        (
            "| Corpus | Items (finished) | CAS instructions | Top-level calls | Cacheable | Repeats | "
            "Repeat rate | Saved, all repeats | Saved, LRU 1000 | Saved without the top process | "
            "Saved, misses over 1M only | Saved, share of call instructions |"
        ),
        "|---|---|---|---|---|---|---|---|---|---|---|---|",
    ]
    for c in corpora.values():
        calls = sum(s["calls"] for s in c.fn.values())
        unc = sum(s["uncacheable"] for s in c.fn.values())
        reps = sum(s["repeats"] for s in c.fn.values())
        saved = c.policy["all"]["unbounded"]["saved"]
        lru = c.policy["all"]["lru"]["saved"]
        top = max(c.item_saved, key=lambda pair: pair[0], default=(0, None))
        rest = saved - top[0]
        top_cas = top[1]["cas0"] if top[1] else 0
        big = c.policy["cost > 1M"]["unbounded"]["saved"]
        lines.append(
            f"| {c.name} | {c.items} ({c.completed}) | {fmt(c.cas[0])} | {calls} | {calls - unc} | {reps} | "
            f"{pct(reps, calls)} | {fmt(saved)} ({pct(saved, c.cas[0])}) | {fmt(lru)} ({pct(lru, c.cas[0])}) | "
            f"{fmt(rest)} ({pct(rest, c.cas[0] - top_cas)}) | {fmt(big)} ({pct(big, c.cas[0])}) | "
            f"{pct(saved, sum(s['cost'] for s in c.fn.values()))} |"
        )
    return lines + [""]


def detail(c, top):
    lines = [f"## {c.name}", ""]
    calls = sum(s["calls"] for s in c.fn.values())
    lines.append(
        f"{c.items} processes, {c.completed} finished, {c.timeouts} stopped (limit or crash); "
        f"CAS instructions {fmt(c.cas[0])} (first pass), of which top-level calls of wrapped entry points "
        f"{pct(sum(s['cost'] for s in c.fn.values()), c.cas[0])} (the rest is constructors, operators, "
        f"printing and module-level work); harness overhead removed: {fmt(c.overhead)}."
    )
    lines.append("")
    lines += [
        "### Per function (top by repeat cost)",
        "",
        "| Function | Calls | Repeats | Repeat rate | Instructions | Repeat instructions | Share of CAS |",
        "|---|---|---|---|---|---|---|",
    ]
    ranked = sorted(
        c.fn.items(), key=lambda kv: (-kv[1]["repeat_cost"], -kv[1]["cost"])
    )
    for fn, s in ranked[:top]:
        lines.append(
            f"| `{fn}` | {s['calls']} | {s['repeats']} | {pct(s['repeats'], s['calls'])} | "
            f"{fmt(s['cost'])} | {fmt(s['repeat_cost'])} | {pct(s['repeat_cost'], c.cas[0])} |"
        )
    lines.append("")
    lines += [
        "### Policies (saved share of CAS instructions; memory per process)",
        "",
        (
            "| Policy | Hits | Saved | Saved, LRU 1000 | Held nodes, sum over processes (largest process) | "
            "Held bytes, est. | Held only by the cache: nodes (bytes, est.) | LRU 1000: held only by the cache |"
        ),
        "|---|---|---|---|---|---|---|---|",
    ]
    for p, _ in POLICIES:
        u, l = c.policy[p]["unbounded"], c.policy[p]["lru"]
        own = lambda s: (
            f"{fmt(s['own_nodes'])} ({fmt(s['own_nodes'] * BYTES_PER_NODE)}B)"
            if s["own_items"]
            else "n/a"
        )
        lines.append(
            f"| {p} | {u['hits']} | {pct(u['saved'], c.cas[0])} | {pct(l['saved'], c.cas[0])} | "
            f"{fmt(u['sum_peak_nodes'])} ({fmt(u['peak_nodes'])}) | {fmt(u['sum_peak_nodes'] * BYTES_PER_NODE)}B | "
            f"{own(u)} | {own(l)} |"
        )
    lines.append("")
    if c.cas[1]:
        lines += [
            "### Rerun scenario (modeled: the whole program run twice in one process)",
            "",
            "| Policy | Second-pass hits | Second-pass CAS saved | LRU 1000 |",
            "|---|---|---|---|",
        ]
        for p, _ in POLICIES:
            u, l = c.rerun[p]["unbounded"], c.rerun[p]["lru"]
            lines.append(
                f"| {p} | {u['hits']} | {pct(u['saved'], c.cas[1])} | {pct(l['saved'], c.cas[1])} |"
            )
        lines.append(
            f"\n{c.rerun_items} processes ran both passes whole. First pass {fmt(c.rerun_first)}, second pass "
            f"{fmt(c.cas[1])} CAS instructions (the engine's own caches already make the second pass "
            f"{pct(c.rerun_first - c.cas[1], c.rerun_first)} cheaper: internal caches and warm-up). "
            f"The top process holds {pct(max(c.rerun_item_saved, default=0), sum(c.rerun_item_saved))} of the "
            f"second-pass savings; {sum(1 for v in c.rerun_item_saved if v > 0)} processes save anything. "
            f"Per process (second pass over 100M instructions, {len(c.rerun_shares)} processes), the share a "
            f"cache would save: median {quantile(c.rerun_shares, 0.5)}, 90th percentile "
            f"{quantile(c.rerun_shares, 0.9)}. Second-pass repeats by function: "
            + ", ".join(f"`{k}` {fmt(v)}" for k, v in c.rerun_fn.most_common(8))
            + ".\n"
        )
    lines += [
        "### Top repeated call sites",
        "",
        "| Item | Cell/test, line | Function | Repeats | Saved | Key shape |",
        "|---|---|---|---|---|---|",
    ]
    for site, s in sorted(c.sites.items(), key=lambda kv: -kv[1]["saved"])[:top]:
        _, cell, line, fn = site
        shape = c.summaries.get(s["key"], "").replace("|", "/")[:90]
        lines.append(
            f"| {link(c.site_item[site])} | {cell}, {line} | `{fn}` | {s['repeats']} | "
            f"{fmt(s['saved'])} | `{shape}` |"
        )
    lines.append("")
    total_saved = sum(s for s, _ in c.item_saved)
    ranked_items = sorted((s for s, _ in c.item_saved), reverse=True)
    with_hits = sum(1 for s in ranked_items if s > 0)
    shares = [
        saved / item["cas0"] for saved, item in c.item_saved if item["cas0"] > 1e8
    ]
    lines.append(
        f"Concentration: {with_hits} of {c.items} processes save anything; the top 5 hold "
        f"{pct(sum(ranked_items[:5]), total_saved)} of the saved instructions. Per process "
        f"(over 100M CAS instructions, {len(shares)} processes): median {quantile(shares, 0.5)}, "
        f"90th percentile {quantile(shares, 0.9)} saved."
    )
    unc = sum(c.why.values())
    lines.append(
        f"Uncacheable calls: {unc} of {calls} ({pct(unc, calls)}), "
        f"{fmt(sum(c.why_cost.values()))} instructions; reasons: "
        + ", ".join(f"{k} {v}" for k, v in c.why.most_common(8))
        + "."
    )
    lines.append(
        f"One cache shared by all processes (a persistent disk cache, keys of earlier processes): "
        f"first-in-process calls already seen elsewhere would save a further {fmt(c.shared_saved)} "
        f"({pct(c.shared_saved, c.cas[0])} of CAS)."
    )
    i = c.integrate
    lines.append(
        f"`integrate` of an exact earlier `diff` result: {i['from_diff']} of {i['calls']} integrate calls "
        f"({fmt(i['from_diff_cost'])} of {fmt(i['cost'])} integrate instructions)."
    )
    lines.append(
        "Identical key, different result: "
        + (", ".join(f"`{k}` {v}" for k, v in c.mismatch.most_common()) or "none")
        + "."
    )
    lines.append("")
    return lines
