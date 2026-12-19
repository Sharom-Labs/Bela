"""Reduce package tests ``packages/*/*.tst`` (modified BSD) to problems.

Reads top-level statements (ended by ``;`` or ``$``; ``%`` comments and
``comment ... ;`` blocks removed) of the form

- ``testint(f, x)`` or ``int(f, x)``: an indefinite integral, checked by
  differentiation;
- ``int(f, x, a, b)``: a definite integral, checked by quadrature when it
  has no parameters;
- ``limit(f, x, a)``, ``limit!+``, ``limit!-``, ``mrv_limit`` with the
  expected value in a trailing ``% value`` comment (Reduce's test files
  write the answer there); without one the limit is skipped.

Single-line assignments ``name := expr`` are substituted into later
statements. ``on rounded`` (floating-point mode) disables conversion of
expected values until ``off rounded``. Reduce's ``infinity`` at a finite
two-sided point doesn't say which infinity, so such expectations accept any
infinite answer (``expected_any_infinity``).
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import re

from just.corpora._corpora_expr import REDUCE, REDUCE_FUNCS, Unconvertible, emit, parse
from just.corpora._corpora_problem import make

PREFIX = set(REDUCE_FUNCS)


def statements(text: str):
    """(line, statement, trailing comment) triples."""
    # Drop comment ... ; blocks (case-insensitive keyword at a statement start).
    out = []
    buf, start, _n = [], 1, 1
    lines = text.splitlines()
    in_comment = False
    for i, raw in enumerate(lines, 1):
        line = raw
        if in_comment:
            if ";" in line or "$" in line:
                line = re.split(r"[;$]", line, maxsplit=1)[1]
                in_comment = False
            else:
                continue
        code, _, comment = line.partition("%")
        while True:
            m = re.search(r"(?i)(^|[;$\s])comment\b", code)
            if not m:
                break
            rest = code[m.end() :]
            if ";" in rest or "$" in rest:
                code = (
                    code[: m.start(0) + len(m.group(1))]
                    + re.split(r"[;$]", rest, maxsplit=1)[1]
                )
            else:
                code = code[: m.start(0) + len(m.group(1))]
                in_comment = True
                break
        parts = re.split(r"([;$])", code)
        for j in range(0, len(parts), 2):
            piece = parts[j]
            if not buf:
                start = i
            if piece.strip():
                buf.append(piece.strip())
            if j + 1 < len(parts):
                stmt = " ".join(buf).strip()
                buf = []
                if stmt:
                    has_more = any(p.strip() for p in parts[j + 2 :: 2])
                    out.append((start, stmt, "" if has_more else comment.strip()))
    return out


def _p(text):
    return parse(text, prefix_functions=PREFIX, implicit_mul=True)


class FileConverter:
    def __init__(self, name: str):
        self.name = name
        self.env: dict[str, tuple | None] = {}
        self.problems: list[dict] = []
        self.skipped: list[tuple[int, str, str]] = []
        self.seen = 0
        self.rounded = False

    def _emit(self, node, syms):
        for name in _names(node):
            if self.env.get(name, "") is None:
                raise Unconvertible(f"depends on unconvertible {name}")
        env = {k: v for k, v in self.env.items() if v is not None}
        return emit(node, REDUCE, env, syms)

    def statement(self, line, stmt, comment):
        s = stmt.strip()
        low = s.lower()
        if re.match(r"on\b.*\brounded\b", low):
            self.rounded = True
        if re.match(r"off\b.*\brounded\b", low):
            self.rounded = False
        m = re.match(r"([A-Za-z][A-Za-z0-9_]*)\s*:=\s*(.+)$", s, re.DOTALL)
        if m and "!" not in s:
            name, rhs = m.groups()
            try:
                used: set[str] = set()
                self.env[name] = (self._emit(_p(rhs), used), used)
            except Unconvertible:
                self.env[name] = None
            return
        m = re.match(
            r"(testint|int|limit!\+|limit!-|limit|mrv_limit)\s*\((.*)\)$", s, re.DOTALL
        )
        if not m:
            return
        self.seen += 1
        fn, body = m.groups()
        try:
            self.convert(line, fn, body, s, comment)
        except Unconvertible as exc:
            self.skipped.append((line, s, str(exc)))
        except RecursionError:
            self.skipped.append((line, s, "too deep"))

    def add(self, line, kind, raw, syms, **fields):
        self.problems.append(make("reduce", self.name, line, kind, raw, syms, **fields))

    def convert(self, line, fn, body, raw, comment):
        node = _p(f"f({body})")
        args = node[2]
        syms: set[str] = set()
        if fn in ("testint", "int"):
            if len(args) not in (2, 4) or args[1][0] != "id":
                raise Unconvertible("int arguments")
            x = args[1][1]
            f = self._emit(args[0], syms)
            syms.add(x)
            if len(args) == 2:
                self.add(line, "integrate", raw, syms, expr=f, var=x, expected=None)
                return
            lo, hi = self._emit(args[2], syms), self._emit(args[3], syms)
            expected = self._expected(comment, syms)
            self.add(
                line,
                "definite",
                raw,
                syms,
                expr=f,
                var=x,
                a=lo,
                b=hi,
                expected=expected,
            )
            return
        if len(args) != 3 or args[1][0] != "id":
            raise Unconvertible("limit arguments")
        expected = self._expected(comment, syms)
        if expected is None:
            raise Unconvertible("no expected value comment")
        x = args[1][1]
        f = self._emit(args[0], syms)
        pt = self._emit(args[2], syms)
        direction = {"limit!+": "+", "limit!-": "-"}.get(fn, "+-")
        if pt == "oo":
            direction = "-"
        elif pt == "(-oo)":
            direction = "+"
        syms.add(x)
        any_inf = direction == "+-" and expected in ("oo", "(-oo)")
        self.add(line, "limit", raw, syms, expr=f, var=x, point=pt, dir=direction,
                 expected=expected, expected_any_infinity=any_inf)  # fmt: skip

    def _expected(self, comment, syms):
        c = comment.strip().lstrip("%").strip()
        if not c or self.rounded:
            return None
        c = re.sub(r"\s+", " ", c)
        c = re.sub(r"^- infinity$", "-infinity", c)
        try:
            return self._emit(_p(c), syms)
        except (Unconvertible, RecursionError):
            return None


def _names(node):
    if node[0] == "id":
        yield node[1]
    for c in node[1:]:
        if isinstance(c, tuple):
            yield from _names(c)
        elif isinstance(c, list):
            for x in c:
                yield from _names(x)


def convert_file(path: Path) -> FileConverter:
    fc = FileConverter(f"{path.parent.name}/{path.name}")
    for line, stmt, comment in statements(
        path.read_text(errors="replace", encoding="utf-8")
    ):
        fc.statement(line, stmt, comment)
    return fc


def convert(root: Path):
    problems, stats = [], {"files": 0, "tests_seen": 0, "converted": 0, "skipped": []}
    for path in sorted((root / "packages").glob("*/*.tst")):
        fc = convert_file(path)
        stats["files"] += 1
        stats["tests_seen"] += fc.seen
        stats["converted"] += len(fc.problems)
        stats["skipped"] += [(fc.name, *s) for s in fc.skipped]
        problems += fc.problems
    return problems, stats
