"""Differential fuzzer, part 4: shrink a failing description to a minimal one.

Greedy delta debugging over the description tree: try replacing a node with
one of its subtrees, with a trivial leaf, or (for n-ary nodes) without one
argument, and keep any strictly cheaper candidate that still fails the same
way. Repeat until no candidate is accepted or the budget runs out. Pure: the
caller's ``fails(desc)`` decides what "still fails" means.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import time

SMALL_INTS = {0, 1, -1, 2}
TRIVIAL = [["int", 0], ["int", 1], ["sym", "x"], ["int", 2], ["int", -1]]


def is_node(d) -> bool:
    return isinstance(d, list) and bool(d) and isinstance(d[0], str)


def children(d):
    """(path, child) pairs of a node; a list of nodes (matrix entries) nests."""
    for i, a in enumerate(d[1:], 1):
        if is_node(a):
            yield (i,), a
        elif isinstance(a, list):
            for j, b in enumerate(a):
                if is_node(b):
                    yield (i, j), b


def cost(d) -> int:
    """Nodes, with non-trivial leaves counting double (so 0 beats 7/3)."""
    if not is_node(d):
        return 0
    if d[0] == "table":
        from just.fuzzing._fuzz_table import cost as table_cost

        return table_cost(d)
    own = 1
    if (
        d[0] == "int"
        and d[1] not in SMALL_INTS
        or d[0] in ("rat", "float", "const")
        or (d[0] == "sym" and d[1] != "x")
    ):
        own = 2
    return own + sum(cost(c) for _, c in children(d))


def nodes(d, path=()):
    """Every (path, node), outermost first."""
    yield path, d
    for p, c in children(d):
        yield from nodes(c, path + p)


def get(d, path):
    for i in path:
        d = d[i]
    return d


def replace(d, path, new):
    """A copy of ``d`` with the node at ``path`` replaced by ``new``."""
    if not path:
        return new
    out = list(d)
    if len(path) >= 2 and not is_node(d[path[0]]):
        inner = list(d[path[0]])
        inner[path[1]] = replace(inner[path[1]], path[2:], new)
        out[path[0]] = inner
        return out
    out[path[0]] = replace(d[path[0]], path[1:], new)
    return out


def _variants(node):
    """Simpler candidates for one node, roughly most aggressive first."""
    out = [c for _, c in children(node)]
    t = node[0]
    if t in ("add", "mul", "bool", "finiteset") and len(node) > 3:
        out += [
            node[:i] + node[i + 1 :] for i in range(2 if t == "bool" else 1, len(node))
        ]
    if t == "matrix" and node[1] * node[2] > 1:
        out.append(["matrix", 1, 1, [node[3][0]]])
        if node[1] >= 2 and node[2] >= 2:
            entries = node[3]
            m = node[2]
            out.append(
                ["matrix", 2, 2, [entries[0], entries[1], entries[m], entries[m + 1]]]
            )
    if t == "pw":
        out.append(["pw", node[1], ["bconst", "true"], node[3]])
    if t == "float" and node[2] is not None:
        out.append(["float", node[1], None])
    out += TRIVIAL
    return out


def shrink(desc, fails, *, max_tries: int = 300, deadline: float | None = None):
    """The cheapest description found that still ``fails``; and tries used."""
    best, tries = desc, 0
    improved = True
    while improved:
        improved = False
        for path, node in list(nodes(best)):
            for cand in _variants(node):
                new = replace(best, path, cand)
                if cost(new) >= cost(best):
                    continue
                if tries >= max_tries or (deadline and time.monotonic() > deadline):
                    return best, tries
                tries += 1
                if fails(new):
                    best, improved = new, True
                    break
            if improved:
                break
    return best, tries


def shrink_case(c: dict, fails, **budget) -> tuple[dict, int]:
    """Shrink a case's description, then its operation argument if it is one."""
    if c["kind"] in ("table", "table-c"):
        from just.fuzzing._fuzz_table import shrink_case as table_shrink

        return table_shrink(c, fails, **budget)
    desc, used = shrink(c["desc"], lambda d: fails({**c, "desc": d}), **budget)
    out = {**c, "desc": desc}
    arg = c.get("arg")
    if isinstance(arg, list) and arg and is_node(arg):
        new, more = shrink(arg, lambda a: fails({**out, "arg": a}), **budget)
        out["arg"], used = new, used + more
    elif isinstance(arg, list) and len(arg) == 2 and all(is_node(a) for a in arg):
        # subs/xreplace: [old, new]; shrink the replacement value
        new, more = shrink(
            arg[1], lambda a: fails({**out, "arg": [arg[0], a]}), **budget
        )
        out["arg"], used = [arg[0], new], used + more
    return out, used
