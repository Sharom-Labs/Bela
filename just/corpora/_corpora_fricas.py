"""FriCAS ``src/input/*.input`` (BSD-3-Clause) to problems.

Reads the unit-test calls of the FriCAS test files:

- ``testIntegrate("f", "x", ...)`` (and the ``xf1``/``xf2`` variants, which
  FriCAS itself expects to fail) and ``testTrue("(res := integrate(f, x);
  true)")``: an indefinite integral, checked by differentiation;
- ``test_limit("f", "v")`` (limit.input: at +infinity);
- ``testEquals("A", "B")`` / ``xftestEquals`` where A is ``integrate(f, x)``,
  ``integrate(f, x = a..b)``, ``limit(f, x = a[, "left"|"right"])``,
  ``D(integrate(f, x), x)``, ``D(f, x)``, or a simplifier applied to E
  (``normalize``, ``simplify``, ...): a check against B.

Single-line assignments ``name := expr`` earlier in a file are substituted
into later strings. Anything else, or anything the expression tables
(``_corpora_expr``) can't map, is skipped and counted.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import re

from just.corpora._corpora_expr import FRICAS, Unconvertible, emit, parse
from just.corpora._corpora_problem import make

SIMPLIFIERS = {
    "normalize", "simplify", "simplifyExp", "simplifyLog", "rootSimp",
    "expandLog", "expand", "factor", "radicalSimplify", "htrigs",
    "complexNormalize", "realLiouvillian",
}  # fmt: skip
TEST_CALLS = {
    "testIntegrate", "xf1testIntegrate", "xf2testIntegrate", "test_limit",
    "testEquals", "xftestEquals", "testTrue", "xftestTrue",
}  # fmt: skip


def logical_lines(text: str):
    """(line number, statement) with continuations joined: a trailing ``_``
    or unbalanced parentheses (outside strings)."""
    buf, start, depth = [], 0, 0
    for n, line in enumerate(text.splitlines(), 1):
        stripped = re.sub(r"\s--.*$|^--.*$", "", line).rstrip()
        if not buf:
            start = n
        cont = stripped.endswith("_") and not stripped.endswith('_"')
        if cont:
            stripped = stripped[:-1]
        buf.append(stripped.strip() if buf else stripped)
        depth = _depth("".join(buf))
        if cont or depth > 0:
            continue
        yield start, " ".join(buf)
        buf = []
    if buf:
        yield start, " ".join(buf)


def _strip_strings(s: str) -> str:
    return re.sub(r'"(?:_"|[^"])*"', '""', s)


def _depth(s: str) -> int:
    t = _strip_strings(s)
    return t.count("(") - t.count(")") + t.count("[") - t.count("]")


def string_args(stmt: str):
    """(callee, [string args]) for ``name("..", "..", ...)``, else None."""
    # Adjacent string literals concatenate ("a" "b" is "ab").
    stmt = re.sub(r'(?<!_)"\s+"', "", stmt)
    m = re.match(r"\s*([A-Za-z_][A-Za-z0-9_]*)\s*\((.*)\)\s*$", stmt, re.DOTALL)
    if not m or m.group(1) not in TEST_CALLS:
        return None
    args = re.findall(r'"((?:_"|[^"])*)"', m.group(2))
    rest = re.sub(r'"(?:_"|[^"])*"', "", m.group(2))
    if rest.replace(",", "").strip():
        return None  # a non-string argument
    return m.group(1), [a.replace('_"', '"') for a in args]


class FileConverter:
    def __init__(self, name: str):
        self.name = name
        self.env: dict[str, tuple | None] = {}
        self.problems: list[dict] = []
        self.skipped: list[tuple[int, str, str]] = []
        self.seen = 0

    def code(self, text, symbols):
        node = parse(text)
        return node, self._emit(node, symbols)

    def _emit(self, node, symbols):
        for name in _names(node):
            if name in self.env and self.env[name] is None:
                raise Unconvertible(f"depends on unconvertible {name}")
        env = {k: v for k, v in self.env.items() if v is not None}
        return emit(node, FRICAS, env, symbols)

    def statement(self, line: int, stmt: str):
        s = stmt.strip()
        if not s or s.startswith(")"):
            if s.startswith(")clear"):
                self.env.clear()
            return
        m = re.match(r"([A-Za-z][A-Za-z0-9_]*)\s*:=\s*(.+)$", s)
        if m and "==" not in s and '"' not in s:
            name, rhs = m.groups()
            try:
                used: set[str] = set()
                self.env[name] = (self._emit(parse(rhs), used), used)
            except Unconvertible:
                self.env[name] = None
            return
        call = string_args(s)
        if call is None:
            return
        fn, args = call
        if fn in ("testTrue", "xftestTrue"):
            m = re.match(
                r"\(res := (integrate\(.*\)); true\)$", args[0] if args else ""
            )
            if not m:
                return
            fn, args = "testEquals", [m.group(1)]
        self.seen += 1
        try:
            self.convert(line, fn, args, s)
        except Unconvertible as exc:
            self.skipped.append((line, s, str(exc)))
        except RecursionError:
            self.skipped.append((line, s, "too deep"))

    def add(self, line, kind, raw, symbols, **fields):
        self.problems.append(
            make("fricas", self.name, line, kind, raw, symbols, **fields)
        )

    def convert(self, line, fn, args, raw):
        syms: set[str] = set()
        if fn.endswith("testIntegrate"):
            if len(args) < 2:
                raise Unconvertible("arguments")
            _, f = self.code(args[0], syms)
            x = _symbol(args[1])
            syms.add(x)
            note = "xfail in FriCAS" if fn.startswith("xf") else ""
            self.add(
                line, "integrate", raw, syms, expr=f, var=x, expected=None, note=note
            )
            return
        if fn == "test_limit":
            _, f = self.code(args[0], syms)
            _, v = self.code(args[1], syms)
            syms.add("x")
            self.add(
                line,
                "limit",
                raw,
                syms,
                expr=f,
                var="x",
                point="oo",
                dir="-",
                expected=v,
            )
            return
        # testEquals / xftestEquals
        note = "xfail in FriCAS" if fn.startswith("xf") else ""
        node = parse(args[0])
        expected = None
        if len(args) > 1:
            try:
                expected = self._emit(parse(args[1]), syms)
            except Unconvertible:
                expected = None
        if node[0] != "call":
            raise Unconvertible("not a recognised operation")
        op, a = node[1], node[2]
        if op == "D" and len(a) == 2 and a[1][0] == "id":
            x = a[1][1]
            inner = a[0]
            if inner[0] == "call" and inner[1] == "integrate" and len(inner[2]) == 2:
                if inner[2][1] == ("id", x):
                    f = self._emit(inner[2][0], syms)
                    syms.add(x)
                    self.add(
                        line,
                        "integrate",
                        raw,
                        syms,
                        expr=f,
                        var=x,
                        expected=None,
                        note=note,
                    )
                    return
                raise Unconvertible("D of a definite integral")
            if expected is None:
                raise Unconvertible("expected answer")
            f = self._emit(inner, syms)
            syms.add(x)
            self.add(
                line, "diff", raw, syms, expr=f, var=x, expected=expected, note=note
            )
            return
        if op == "integrate" and len(a) >= 2:
            if len(a) == 3 and not (a[2][0] in ("str", "id") and "ole" in a[2][1]):
                raise Unconvertible("integrate option")
            f = self._emit(a[0], syms)
            if a[1][0] == "id":
                x = a[1][1]
                syms.add(x)
                self.add(
                    line,
                    "integrate",
                    raw,
                    syms,
                    expr=f,
                    var=x,
                    expected=None,
                    note=note,
                )
                return
            if a[1][:2] == ("bin", "=") and a[1][3][:2] == ("bin", ".."):
                x = _id(a[1][2])
                lo = self._emit(a[1][3][2], syms)
                hi = self._emit(a[1][3][3], syms)
                if expected is None:
                    raise Unconvertible("expected answer")
                syms.add(x)
                self.add(line, "definite", raw, syms, expr=f, var=x, a=lo, b=hi,
                         expected=expected, note=note)  # fmt: skip
                return
            raise Unconvertible("integrate form")
        if op == "limit" and len(a) in (2, 3) and a[1][:2] == ("bin", "="):
            x = _id(a[1][2])
            pt = self._emit(a[1][3], syms)
            if x in _names(a[1][3]):
                raise Unconvertible("variable in the limit point")
            direction = "+-"
            if pt in ("oo",):
                direction = "-"
            elif pt == "(-oo)":
                direction = "+"
            if len(a) == 3:
                side = a[2][1] if a[2][0] == "str" else None
                if side not in ("left", "right"):
                    raise Unconvertible("limit option")
                direction = "+" if side == "right" else "-"
            if expected is None:
                raise Unconvertible("expected answer")
            f = self._emit(a[0], syms)
            syms.add(x)
            self.add(line, "limit", raw, syms, expr=f, var=x, point=pt, dir=direction,
                     expected=expected, note=note)  # fmt: skip
            return
        if op in SIMPLIFIERS and len(a) == 1:
            if expected is None:
                raise Unconvertible("expected answer")
            e = self._emit(a[0], syms)
            self.add(line, "value", raw, syms, expr=e, expected=expected,
                     note=(note + f" FriCAS {op}").strip())  # fmt: skip
            return
        raise Unconvertible(f"operation {op}")


def _names(node):
    if node[0] == "id":
        yield node[1]
    for c in node[1:]:
        if isinstance(c, tuple):
            yield from _names(c)
        elif isinstance(c, list):
            for x in c:
                yield from _names(x)


def _id(node):
    if node[0] != "id":
        raise Unconvertible("variable")
    return node[1]


def _symbol(text):
    t = text.strip()
    if not re.match(r"[A-Za-z][A-Za-z0-9]?$", t):
        raise Unconvertible(f"variable {t!r}")
    return t


def convert_file(path: Path) -> FileConverter:
    fc = FileConverter(path.name)
    text = path.read_text(errors="replace", encoding="utf-8")
    for line, stmt in logical_lines(text):
        fc.statement(line, stmt)
    return fc


def convert(root: Path):
    """(problems, stats) for every ``src/input/*.input`` under ``root``."""
    problems, stats = [], {"files": 0, "tests_seen": 0, "converted": 0, "skipped": []}
    for path in sorted((root / "src" / "input").glob("*.input")):
        fc = convert_file(path)
        stats["files"] += 1
        stats["tests_seen"] += fc.seen
        stats["converted"] += len(fc.problems)
        stats["skipped"] += [(path.name, *s) for s in fc.skipped]
        problems += fc.problems
    return problems, stats
