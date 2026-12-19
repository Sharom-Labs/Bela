# /// script
# requires-python = ">=3.12"
# ///
"""Module dependency report for bela-core (and who uses it from outside).

    just core-deps                       # module table, edges, cycles
    just core-deps --expand build        # split `build` into its submodules
    just core-deps --detail physics      # inbound sites and non-test outbound sites
    just core-deps --external            # other crates' uses of bela_core::<module>
    just core-deps --py                  # bela-py modules: size and binding density
    just core-deps --check-leaf physics  # fail if the kernel still references physics
    just core-deps --json out.json       # machine-readable graph

How it counts. The module tree is walked from ``lib.rs`` following ``mod``
declarations (``#[path]`` honoured), so every file has a module path. Comments
and string literals are stripped. A *reference* is one path that names an item
of another top-level module: each leaf of a ``use`` tree (``use
crate::physics::{a, b}`` is two), and each qualified path in code
(``crate::physics::units::Quantity``, ``super::super::kind::Kind``,
``bela_core::physics::..`` for other crates). Names reached through crate-root
re-exports (``crate::Expr``, ``crate::series``) are resolved through
``lib.rs``'s ``pub use`` lines. Unqualified uses of an imported name are not
counted again: the numbers count import and qualified sites, not every call.
Private inherent methods are matched only in their defining module and its
descendants (an unrelated ``Iterator::chain`` cannot call fu's private
``Context::chain``). Other same-name methods remain a lexical approximation.
References inside ``#[cfg(test)]`` modules and test files are counted
separately ("test"), since they move with tests rather than needing hooks.

This is a lexical approximation (no macro expansion, no type resolution), good
for the structure, not for exact counts: glob imports count once; a
``use super::*`` brings in nothing countable.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import bisect
import collections
import json
import re
from dataclasses import dataclass, field

ROOT = Path(__file__).resolve().parents[2]
CORE = ROOT / "crates" / "bela-core" / "src"

MOD_DECL = re.compile(
    r"((?:#\[[^\]]*\]\s*)*)(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+(r#)?(\w+)\s*([;{])"
)
PATH_ATTR = re.compile(r'#\[path\s*=\s*"([^"]+)"\]')
QUALIFIED = re.compile(r"\b(crate|super|self|bela_core)((?:\s*::\s*(?:r#)?\w+)+)")
USE_START = re.compile(r"\buse\s+")
IMPL_CONTEXT = re.compile(r"\bimpl\s+(?:crate::)?(?:expr::)?Context\s*\{")
METHOD_CALL = re.compile(r"\.\s*(\w+)\s*(?:::<[^>()]*>)?\s*\(|\bContext::(\w+)\s*\(")


# --------------------------------------------------------------------------
# Lexing helpers


def strip_code(src: str) -> str:
    """Blank out comments, string and char literals (keeping newlines and
    string delimiters, so line numbers and `#[path = ""]` survive)."""
    out = []
    i, n = 0, len(src)
    while i < n:
        c = src[i]
        if c == "/" and i + 1 < n and src[i + 1] == "/":
            j = src.find("\n", i)
            j = n if j < 0 else j
            i = j
            continue
        if c == "/" and i + 1 < n and src[i + 1] == "*":
            depth, j = 1, i + 2
            while j < n and depth:
                if src.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif src.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            out.append("".join("\n" if ch == "\n" else " " for ch in src[i:j]))
            i = j
            continue
        m = re.match(r'(b?r)(#*)"', src[i : i + 300]) if c in "rb" else None
        if m and (i == 0 or not (src[i - 1].isalnum() or src[i - 1] == "_")):
            close = '"' + m.group(2)
            j = src.find(close, i + m.end())
            j = n if j < 0 else j + len(close)
            body = src[i:j]
            keep = body if "path" in src[max(0, i - 12) : i] else ""
            out.append(keep or "".join("\n" if ch == "\n" else " " for ch in body))
            i = j
            continue
        if c == '"':
            j = i + 1
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            body = src[i : j + 1]
            if (
                "path" in src[max(0, i - 12) : i]
                or "include!(" in src[max(0, i - 12) : i]
            ):
                out.append(body)
            else:
                out.append(
                    '"'
                    + "".join("\n" if ch == "\n" else " " for ch in body[1:-1])
                    + '"'
                )
            i = j + 1
            continue
        if c == "'":
            m = re.match(
                r"'(\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^\\'])'", src[i : i + 16]
            )
            if m:
                out.append("' '")
                i += m.end()
                continue
        out.append(c)
        i += 1
    return "".join(out)


def match_brace(text: str, open_idx: int) -> int:
    depth = 0
    for j in range(open_idx, len(text)):
        if text[j] == "{":
            depth += 1
        elif text[j] == "}":
            depth -= 1
            if depth == 0:
                return j
    return len(text) - 1


def split_top(s: str) -> list[str]:
    parts, depth, cur = [], 0, []
    for ch in s:
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        if ch == "," and depth == 0:
            parts.append("".join(cur))
            cur = []
        else:
            cur.append(ch)
    parts.append("".join(cur))
    return [p.strip() for p in parts if p.strip()]


def use_leaves(stmt: str) -> list[tuple[list[str], str]]:
    """Leaves of a use tree: (segments, bound name); globs end in `*`."""
    out: list[tuple[list[str], str]] = []

    def rec(tree: str, prefix: list[str]) -> None:
        tree = tree.strip()
        if not tree:
            return
        if "{" in tree and tree.endswith("}"):
            head, _, rest = tree.partition("{")
            segs = [s.strip() for s in head.split("::") if s.strip()]
            for part in split_top(rest[:-1]):
                rec(part, prefix + segs)
            return
        path, _, alias = tree.partition(" as ")
        segs = prefix + [s.strip() for s in path.split("::") if s.strip()]
        if segs:
            out.append((segs, alias.strip() or segs[-1]))

    rec(re.sub(r"\s+", " ", stmt), [])
    return out


# --------------------------------------------------------------------------
# Module tree


@dataclass
class SrcFile:
    path: Path
    mod: list[str]
    test: bool
    text: str = ""
    lines: int = 0
    test_ranges: list[tuple[int, int]] = field(default_factory=list)
    inline_mods: list[tuple[int, int, list[str]]] = field(default_factory=list)


def walk_tree(lib: Path) -> list[SrcFile]:
    files: list[SrcFile] = []
    seen: set[Path] = set()

    def visit(path: Path, mod: list[str], test: bool) -> None:
        path = path.resolve()
        if path in seen or not path.is_file():
            return
        seen.add(path)
        raw = path.read_text(encoding="utf-8", errors="replace")
        text = strip_code(raw)
        f = SrcFile(
            path,
            mod,
            test or bool(re.search(r"(^|_)tests?(_|\.rs$|$)", path.name)),
            text,
            raw.count("\n") + 1,
        )
        files.append(f)
        is_mod_rs = path.name in ("mod.rs", "lib.rs") or path == lib.resolve()
        base_dir = path.parent if is_mod_rs else path.parent / path.stem
        for m in MOD_DECL.finditer(text):
            attrs, name, kind = m.group(1), m.group(3), m.group(4)
            is_test = "cfg(test)" in attrs.replace(" ", "")
            enclosing = [r for r in f.inline_mods if r[0] < m.start() < r[1]]
            if kind == "{":
                end = match_brace(text, m.end() - 1)
                inner = (enclosing[-1][2] if enclosing else mod) + [name]
                f.inline_mods.append((m.end(), end, inner))
                if is_test:
                    f.test_ranges.append((m.start(), end))
                continue
            if enclosing:
                continue  # file modules inside inline modules: not used here
            pa = PATH_ATTR.search(attrs)
            if pa:
                target = path.parent / pa.group(1)
            else:
                target = base_dir / f"{name}.rs"
                if not target.is_file():
                    target = base_dir / name / "mod.rs"
            visit(target, mod + [name], test or is_test)
        for inc in re.finditer(r'include!\s*\(\s*"([^"]+)"\s*\)', text):
            visit(path.parent / inc.group(1), mod, test)

    visit(lib, [], False)
    return files


# --------------------------------------------------------------------------
# Reference extraction


@dataclass
class Ref:
    src_file: SrcFile
    line: int
    target: list[str]  # absolute path within bela-core (no "crate")
    test: bool
    method: bool = False  # a call of a `Context` method defined in the target


def module_at(f: SrcFile, pos: int) -> list[str]:
    best = f.mod
    for start, end, inner in f.inline_mods:
        if start <= pos <= end and len(inner) > len(best):
            best = inner
    return best


def resolve(
    segs: list[str], cur: list[str], children: dict[tuple, set[str]], external: bool
) -> list[str] | None:
    if not segs:
        return None
    head = segs[0]
    if external:
        return segs[1:] if head == "bela_core" else None
    if head == "crate":
        return segs[1:]
    if head == "bela_core":
        return segs[1:]
    if head in ("super", "self"):
        base = list(cur)
        i = 0
        while i < len(segs) and segs[i] in ("super", "self"):
            if segs[i] == "super":
                if not base:
                    return None
                base.pop()
            i += 1
        return base + segs[i:]
    kids = children.get(tuple(cur), set())
    if head in kids:
        return cur + segs
    return None  # extern crate, std, prelude or a local item


def extract(f: SrcFile, children: dict[tuple, set[str]], external: bool) -> list[Ref]:
    text = f.text
    refs: list[Ref] = []
    line_starts = [0]
    for m in re.finditer("\n", text):
        line_starts.append(m.end())

    def line_of(pos: int) -> int:
        lo, hi = 0, len(line_starts) - 1
        while lo < hi:
            mid = (lo + hi + 1) // 2
            if line_starts[mid] <= pos:
                lo = mid
            else:
                hi = mid - 1
        return lo + 1

    def in_test(pos: int) -> bool:
        return f.test or any(a <= pos <= b for a, b in f.test_ranges)

    masked = list(text)
    for m in USE_START.finditer(text):
        if m.start() > 0 and (
            text[m.start() - 1].isalnum() or text[m.start() - 1] == "_"
        ):
            continue
        depth, j = 0, m.end()
        while j < len(text):
            ch = text[j]
            if ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
            elif ch == ";" and depth == 0:
                break
            if depth < 0:
                break
            j += 1
        stmt = text[m.end() : j]
        if not re.match(r"\s*[\w:{]", stmt) or len(stmt) > 20000:
            continue
        cur = module_at(f, m.start())
        for leaf, _ in use_leaves(stmt):
            if leaf and leaf[-1] in ("self", "*"):
                leaf = leaf[:-1]
            tgt = resolve(leaf, cur, children, external)
            if tgt:
                refs.append(Ref(f, line_of(m.start()), tgt, in_test(m.start())))
        for k in range(m.start(), j):
            if masked[k] != "\n":
                masked[k] = " "
    body = "".join(masked)
    for m in QUALIFIED.finditer(body):
        if m.start() > 0 and body[m.start() - 1] in ":":
            continue
        segs = [m.group(1)] + [
            s.strip().removeprefix("r#") for s in m.group(2).split("::") if s.strip()
        ]
        cur = module_at(f, m.start())
        tgt = resolve(segs, cur, children, external)
        if tgt:
            refs.append(Ref(f, line_of(m.start()), tgt, in_test(m.start())))
    return refs


# --------------------------------------------------------------------------
# Aggregation


class Graph:
    def __init__(self, src: Path, expand: set[str]):
        self.lib = src / "lib.rs"
        self.files = walk_tree(self.lib)
        self.expand = expand
        self.children: dict[tuple, set[str]] = collections.defaultdict(set)
        for f in self.files:
            for i in range(len(f.mod)):
                self.children[tuple(f.mod[:i])].add(f.mod[i])
            for _, _, inner in f.inline_mods:
                self.children[tuple(inner[:-1])].add(inner[-1])
        self.root_alias = self._root_aliases()

    def _root_aliases(self) -> dict[str, list[str]]:
        lib = next(f for f in self.files if f.mod == [])
        alias: dict[str, list[str]] = {}
        for m in re.finditer(r"\bpub\s+use\s+([^;]+);", lib.text):
            stmt = m.group(1)
            for leaf, name in use_leaves(stmt):
                if leaf and leaf[-1] != "*" and leaf[0] in self.children[()]:
                    alias[name] = leaf
        return alias

    def canonical(self, tgt: list[str]) -> list[str]:
        if tgt and tgt[0] in self.root_alias and tgt[0] not in self.children[()]:
            return self.root_alias[tgt[0]] + tgt[1:]
        return tgt

    def unit(self, mod: list[str]) -> str:
        """Report unit of a module path: its top-level module, or
        `top/sub` for expanded modules; root items are `lib`."""
        if not mod:
            return "lib"
        top = mod[0]
        if top not in self.children[()]:
            return "lib"
        if top in self.expand and len(mod) > 1:
            if mod[1] in self.children[(top,)]:
                return f"{top}/{mod[1]}"
            return f"{top}/(root)"
        if top in self.expand:
            return f"{top}/(root)"
        return top

    def internal_refs(self, methods: bool = True) -> list[Ref]:
        out = []
        for f in self.files:
            for r in extract(f, self.children, external=False):
                r.target = self.canonical(r.target)
                out.append(r)
        if methods:
            out.extend(self.method_refs())
        return out

    def context_methods(self) -> dict[str, list[str]]:
        """Inherent `Context` methods whose name is defined exactly once in
        the crate (as any `fn`): name -> defining module path."""
        defs: dict[str, list[list[str]]] = collections.defaultdict(list)
        all_fns = collections.Counter()
        self.private_method_scopes: dict[str, list[str]] = {}
        for f in self.files:
            for m in re.finditer(r"\bfn\s+(\w+)", f.text):
                all_fns[m.group(1)] += 1
            for m in IMPL_CONTEXT.finditer(f.text):
                end = match_brace(f.text, m.end() - 1)
                body = f.text[m.end() : end]
                depth = 0
                for tok in re.finditer(r"[{}]|(\bpub\b[^\n{};]*?)?\bfn\s+(\w+)", body):
                    t = tok.group(0)
                    if t == "{":
                        depth += 1
                    elif t == "}":
                        depth -= 1
                    elif depth == 0:
                        name = tok.group(2)
                        scope = module_at(f, m.start())
                        defs[name].append(scope)
                        # A private method (no `pub`) is callable only inside
                        # its defining module and descendants; method_refs
                        # skips calls elsewhere (`Iterator::chain` against
                        # fu's private `chain`).
                        if not tok.group(1):
                            self.private_method_scopes[name] = scope
        return {n: ms[0] for n, ms in defs.items() if len(ms) == 1 and all_fns[n] == 1}

    def method_refs(self) -> list[Ref]:
        table = self.context_methods()
        out = []
        for f in self.files:
            here = self.unit(f.mod)
            starts = [0] + [m.end() for m in re.finditer("\n", f.text)]
            for m in METHOD_CALL.finditer(f.text):
                name = m.group(1) or m.group(2)
                mod = table.get(name)
                if mod is None or self.unit(mod) == here:
                    continue
                # Private inherent methods are callable only in their
                # defining module and descendants. In particular, an
                # Iterator::chain outside fu cannot call fu's private
                # Context::chain, despite its unique inherent name.
                scope = self.private_method_scopes.get(name)
                caller = module_at(f, m.start())
                if scope is not None and caller[: len(scope)] != scope:
                    continue
                line = bisect.bisect_right(starts, m.start())
                test = f.test or any(a <= m.start() <= b for a, b in f.test_ranges)
                out.append(Ref(f, line, mod + [name], test, method=True))
        return out

    def lines_by_unit(self) -> dict[str, tuple[int, int]]:
        acc: dict[str, list[int]] = collections.defaultdict(lambda: [0, 0])
        for f in self.files:
            u = self.unit(f.mod)
            acc[u][0] += f.lines
            acc[u][1] += 1
        return {k: (v[0], v[1]) for k, v in acc.items()}


def tarjan(nodes: list[str], edges: dict[str, set[str]]) -> list[list[str]]:
    index, low, on, stack, out = {}, {}, set(), [], []
    counter = [0]
    sys.setrecursionlimit(10000)

    def strong(v: str) -> None:
        index[v] = low[v] = counter[0]
        counter[0] += 1
        stack.append(v)
        on.add(v)
        for w in edges.get(v, ()):
            if w not in index:
                strong(w)
                low[v] = min(low[v], low[w])
            elif w in on:
                low[v] = min(low[v], index[w])
        if low[v] == index[v]:
            comp = []
            while True:
                w = stack.pop()
                on.discard(w)
                comp.append(w)
                if w == v:
                    break
            if len(comp) > 1:
                out.append(sorted(comp))

    for v in nodes:
        if v not in index:
            strong(v)
    return out


def internal_report(args) -> dict:
    g = Graph(CORE, set(args.expand))
    refs = g.internal_refs(methods=not args.no_methods)
    lines = g.lines_by_unit()
    edge = collections.Counter()  # (a, b, test) -> sites
    edge_files: dict[tuple, set] = collections.defaultdict(set)
    for r in refs:
        a, b = g.unit(r.src_file.mod), g.unit(r.target)
        if a == b:
            continue
        edge[(a, b, r.test)] += 1
        edge_files[(a, b)].add(r.src_file.path)
    units = sorted(lines, key=lambda u: -lines[u][0])
    prod: dict[str, set[str]] = collections.defaultdict(set)
    for a, b, t in edge:
        if not t and b != "lib" and a != "lib":
            prod[a].add(b)
    sccs = tarjan(units, prod)
    data = {
        "units": {u: {"lines": lines[u][0], "files": lines[u][1]} for u in units},
        "edges": [
            {
                "from": a,
                "to": b,
                "sites": edge[(a, b, False)],
                "test_sites": edge[(a, b, True)],
                "files": len(edge_files[(a, b)]),
            }
            for (a, b) in sorted({(a, b) for a, b, _ in edge})
        ],
        "cycles": sccs,
    }
    if args.check_leaf:
        bad = [
            r
            for r in refs
            if not r.test
            and g.unit(r.target) == args.check_leaf
            and g.unit(r.src_file.mod) != args.check_leaf
        ]
        for r in bad:
            rel = r.src_file.path.relative_to(ROOT).as_posix()
            print(f"{rel}:{r.line}: references {'::'.join(r.target)}")
        print(f"{len(bad)} inbound non-test references to `{args.check_leaf}`")
        sys.exit(1 if bad else 0)
    if args.detail:
        detail_report(g, refs, args.detail)
        return data
    print_internal(data, args)
    return data


def print_internal(data: dict, args) -> None:
    units = data["units"]
    out_n = collections.Counter()
    in_n = collections.Counter()
    out_t = collections.Counter()
    in_t = collections.Counter()
    out_mods: dict[str, set] = collections.defaultdict(set)
    in_mods: dict[str, set] = collections.defaultdict(set)
    for e in data["edges"]:
        out_n[e["from"]] += e["sites"]
        in_n[e["to"]] += e["sites"]
        out_t[e["from"]] += e["test_sites"]
        in_t[e["to"]] += e["test_sites"]
        if e["sites"]:
            out_mods[e["from"]].add(e["to"])
            in_mods[e["to"]].add(e["from"])
    print("## Modules (non-test reference sites; test sites in parentheses)\n")
    print("| Module | Lines | Files | Out sites | Out mods | In sites | In mods |")
    print("|---|---:|---:|---:|---:|---:|---:|")
    for u, info in units.items():
        print(
            f"| {u} | {info['lines']} | {info['files']} | {out_n[u]} ({out_t[u]}) | "
            f"{len(out_mods[u])} | {in_n[u]} ({in_t[u]}) | {len(in_mods[u])} |"
        )
    print("\n## Edges (from -> to: sites, test sites, files)\n")
    by_from = collections.defaultdict(list)
    for e in data["edges"]:
        by_from[e["from"]].append(e)
    for u in units:
        es = sorted(by_from.get(u, []), key=lambda e: -(e["sites"] + e["test_sites"]))
        if not es:
            continue
        parts = [
            f"{e['to']} {e['sites']}"
            + (f"+{e['test_sites']}t" if e["test_sites"] else "")
            for e in es
            if e["sites"] + e["test_sites"] >= args.min
        ]
        if parts:
            print(f"- **{u}** -> " + ", ".join(parts))
    print("\n## Cycles (strongly connected components, non-test edges)\n")
    for comp in data["cycles"]:
        size = sum(units[u]["lines"] for u in comp)
        print(f"- {len(comp)} modules, {size} lines: {', '.join(comp)}")
    print("\n## Mutual pairs (a <-> b: sites a->b / b->a, non-test)\n")
    idx = {(e["from"], e["to"]): e["sites"] for e in data["edges"]}
    pairs = []
    for (a, b), n in idx.items():
        if a < b and n and idx.get((b, a)):
            pairs.append((min(n, idx[(b, a)]), a, b, n, idx[(b, a)]))
    for _, a, b, n, m in sorted(pairs, reverse=True):
        print(f"- {a} <-> {b}: {n} / {m}")


def detail_report(g: Graph, refs: list[Ref], target: str) -> None:
    by_src = collections.defaultdict(list)
    for r in refs:
        a, b = g.unit(r.src_file.mod), g.unit(r.target)
        if b != target or a == target:
            continue
        by_src[a].append(r)
    total = sum(len(v) for v in by_src.values())
    print(f"## Inbound references to `{target}`: {total} sites\n")
    items = collections.Counter(
        "::".join(r.target[:4]) for v in by_src.values() for r in v if not r.test
    )
    print("### By target item (non-test)\n")
    for item, n in items.most_common():
        print(f"- `{item}`: {n}")
    print("\n### By referencing module and file\n")
    for a, rs in sorted(by_src.items(), key=lambda kv: -len(kv[1])):
        print(f"#### {a} ({len(rs)})\n")
        for r in sorted(rs, key=lambda r: (str(r.src_file.path), r.line)):
            rel = r.src_file.path.relative_to(ROOT).as_posix()
            t = (" [test]" if r.test else "") + (" [method]" if r.method else "")
            print(f"- {rel}:{r.line} `{'::'.join(r.target)}`{t}")
        print()

    print(f"## Outbound references from `{target}` (non-test)\n")
    by_target = collections.defaultdict(list)
    for r in refs:
        a, b = g.unit(r.src_file.mod), g.unit(r.target)
        if a == target and b != target and not r.test:
            by_target[b].append(r)
    for b, rs in sorted(by_target.items()):
        print(f"### {b} ({len(rs)})\n")
        for r in sorted(rs, key=lambda r: (str(r.src_file.path), r.line)):
            rel = r.src_file.path.relative_to(ROOT).as_posix()
            method = " [method]" if r.method else ""
            print(f"- {rel}:{r.line} `{'::'.join(r.target)}`{method}")
        print()


def glob_files(src: Path) -> list[SrcFile]:
    """Every .rs file under `src` (crates with generated module lists, as
    the native crates, are not walkable from lib.rs); the module path is
    the file path."""
    out = []
    for path in sorted(src.rglob("*.rs")):
        rel = path.relative_to(src).with_suffix("").parts
        mod = [p for p in rel if p not in ("mod", "lib", "main")]
        raw = path.read_text(encoding="utf-8", errors="replace")
        text = strip_code(raw)
        f = SrcFile(
            path,
            mod,
            bool(re.search(r"(^|_)tests?(_|\.rs$|$)", path.name))
            or "unit_tests" in rel,
            text,
            raw.count("\n") + 1,
        )
        for m in MOD_DECL.finditer(text):
            if m.group(4) == "{" and "cfg(test)" in m.group(1).replace(" ", ""):
                f.test_ranges.append((m.start(), match_brace(text, m.end() - 1)))
        out.append(f)
    return out


def crate_srcs() -> list[tuple[str, Path]]:
    out = []
    for d in sorted((ROOT / "crates").iterdir()):
        if d.name == "bela-core" or not (d / "Cargo.toml").is_file():
            continue
        for rel in ("src/lib.rs", "src/main.rs"):
            if (d / rel).is_file():
                out.append((d.name, d / rel))
                break
    return out


def external_report(args) -> dict:
    g = Graph(CORE, set(args.expand))
    table = collections.Counter()
    files = collections.defaultdict(set)
    detail = collections.defaultdict(list)
    for name, lib in crate_srcs():
        for f in glob_files(lib.parent):
            for r in extract(f, {}, external=True):
                tgt = g.canonical(r.target)
                u = g.unit(tgt)
                table[(name, u)] += 1
                files[(name, u)].add(f.path)
                if args.detail and u == args.detail:
                    detail[name].append((f, r.line, tgt))
    if args.detail:
        print(f"## External references to bela_core::{args.detail}\n")
        for name, rs in sorted(detail.items()):
            print(
                f"### {name} ({len(rs)} sites, {len({f.path for f, _, _ in rs})} files)\n"
            )
            items = collections.Counter("::".join(t[:3]) for _, _, t in rs)
            for item, n in items.most_common():
                print(f"- `{item}`: {n}")
            print()
        return {}
    crates = sorted({c for c, _ in table})
    print("## External uses of bela_core modules (sites / files)\n")
    for c in crates:
        row = sorted(
            ((u, n) for (cc, u), n in table.items() if cc == c), key=lambda kv: -kv[1]
        )
        tot = sum(n for _, n in row)
        print(
            f"- **{c}** ({tot}): "
            + ", ".join(f"{u} {n}/{len(files[(c, u)])}" for u, n in row)
        )
    return {f"{c}->{u}": n for (c, u), n in table.items()}


PY_MARK = re.compile(
    r"#\[py(?:function|methods|class|module)|\bBound<|\bPy<|\bPyResult\b|\bPyAny\b|\bPython<|"
    r"\bpy:\s*Python|\bPyErr\b|\bextract::<|\.extract\(|\bpyo3::|\bintern!|\bPyTuple|\bPyDict|\bPyList"
)


PY_ONLY = {
    # Host-bound by design (docs/design/shared-native-api.md, "Python-only
    # operations"): Python callables, printer subclasses, figures, dispatch
    # over Python types, importing optional modules.
    "plotting",
    "multipledispatch",
    "external",
    "sympy_docs",
    "submodule",
    "epath",
    "strategies",
    "naming",
}


GLUE = {
    # The adapters themselves: the shared-table adapter (value conversion,
    # host services), class registration, exception mapping, module init.
    "native",
    "bindings",
    "lib",
    "exceptions",
}


def py_report(args) -> dict:
    files = glob_files(ROOT / "crates" / "bela-py" / "src")
    acc = collections.defaultdict(lambda: collections.Counter())
    depth = args.py_depth
    for f in files:
        key = "/".join(f.mod[:depth]) or "lib"
        a = acc[key]
        a["files"] += 1
        a["lines"] += f.lines
        code_lines = [ln for ln in f.text.splitlines() if ln.strip()]
        a["code"] += len(code_lines)
        a["py"] += sum(1 for ln in code_lines if PY_MARK.search(ln))
        a["branch"] += len(re.findall(r"\b(?:if|match|for|while|loop)\b", f.text))
        a["host"] += len(
            re.findall(
                r"\.(?:getattr|call1|call0|call|call_method1|call_method0|"
                r"is_instance|import)\b|PyModule::import",
                f.text,
            )
        )
        a["engine"] += len(
            re.findall(
                r"\bbela_(?:core|native\w*|polys|ntheory|mp|"
                r"combinatorics|codegen|holonomic|parsing)::|\bctx\(\)",
                f.text,
            )
        )
        for m in re.finditer(r"\bfn\s+\w+[^{;]*\{", f.text):
            end = match_brace(f.text, m.end() - 1)
            a["fns"] += 1
            a["fn_lines"] += f.text.count("\n", m.start(), end) + 1
    print("## bela-py modules\n")
    print(
        "Per 100 code lines: `branch` = if/match/for/while, `host` = Python object calls "
        "(getattr, call, isinstance, import), `engine` = calls into engine crates. "
        "Class: `py-only` = host-bound by design; `glue` = short functions that mostly "
        "delegate (avg fn <= 12 lines and branch < 12); otherwise `logic` (Python-type "
        "or engine logic that the C API cannot reach).\n"
    )
    print("| Module | Lines | Files | fns | avg fn | branch | host | engine | Class |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---|")
    rows = sorted(acc.items(), key=lambda kv: -kv[1]["lines"])
    out = {}
    totals = collections.Counter()
    for k, a in rows:
        code = max(1, a["code"])
        avg = a["fn_lines"] / max(1, a["fns"])
        br, host, eng = (100 * a[x] / code for x in ("branch", "host", "engine"))
        top = k.split("/")[0]
        if top in PY_ONLY:
            cls = "py-only"
        elif top in GLUE:
            cls = "glue (adapter)"
        else:
            cls = "glue" if avg <= 12 and br < 12 else "logic"
        totals[cls] += a["lines"]
        out[k] = dict(a, avg_fn=avg, cls=cls)
        print(
            f"| {k} | {a['lines']} | {a['files']} | {a['fns']} | {avg:.0f} | {br:.0f} | "
            f"{host:.0f} | {eng:.0f} | {cls} |"
        )
    print("\nLines by class: " + ", ".join(f"{c} {n}" for c, n in totals.most_common()))
    return out


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument(
        "--expand",
        action="append",
        default=[],
        help="report this top-level module's submodules separately (repeatable)",
    )
    ap.add_argument(
        "--detail", help="list every inbound reference to this module (unit name)"
    )
    ap.add_argument(
        "--check-leaf",
        metavar="MODULE",
        help="fail if any other module references MODULE (a peel's step A exit check)",
    )
    ap.add_argument(
        "--external",
        action="store_true",
        help="other workspace crates' references into bela-core",
    )
    ap.add_argument(
        "--py", action="store_true", help="bela-py module sizes and binding density"
    )
    ap.add_argument(
        "--py-depth", type=int, default=1, help="module depth for --py (default 1)"
    )
    ap.add_argument(
        "--no-methods",
        action="store_true",
        help="count only paths, not calls of `Context` methods defined elsewhere",
    )
    ap.add_argument("--min", type=int, default=1, help="hide edges with fewer sites")
    ap.add_argument("--json", help="also write the result as JSON to this file")
    args = ap.parse_args()
    if args.py:
        data = py_report(args)
    elif args.external:
        data = external_report(args)
    else:
        data = internal_report(args)
    if args.json:
        Path(args.json).write_text(json.dumps(data, indent=1), encoding="utf-8")


if __name__ == "__main__":
    main()
