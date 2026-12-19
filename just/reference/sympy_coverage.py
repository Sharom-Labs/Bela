# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0"]
# ///
"""Show, per SymPy module, how many of SymPy's own test functions bela passes.

"Passing" is the guard list tests/py/sympy_suite_passing.txt (regenerate it
with `just sympy-suite --list-passing`); "total" counts every `def test_*`
in SymPy's test files. Tests in files the suite doesn't run yet count as not
passing, so the percentages are lower bounds.

    uv run just/reference/sympy_coverage.py            # top-level modules
    uv run just/reference/sympy_coverage.py --files    # one row per test file
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import re
from collections import Counter

import sympy

ROOT = Path(__file__).resolve().parents[2]
PASSING = ROOT / "tests" / "py" / "sympy_suite_passing.txt"
SYMPY = Path(sympy.__file__).parent
TEST_DEF = re.compile(r"^((?:[@#].*\n)*)def (test_\w+)", re.MULTILINE)
# Tests no implementation can pass here: SymPy expects them to fail
# (@XFAIL), never runs them (@tooslow, @skip, @SKIP), or keeps the package as its
# own (external/, testing/: the suite runs real SymPy there).
NEVER = re.compile(r"^@(XFAIL|tooslow|skip|SKIP)\b", re.MULTILINE)
KEPT = ("external/", "testing/")


def main() -> None:
    by_file = "--files" in sys.argv[1:]
    key = (lambda rel: rel) if by_file else (lambda rel: rel.split("/")[0])

    total: Counter = Counter()
    attainable: Counter = Counter()
    for f in SYMPY.rglob("test_*.py"):
        rel = f.relative_to(SYMPY).as_posix()
        tests = {}
        for decorators, name in TEST_DEF.findall(f.read_text(encoding="utf-8")):
            never = rel.startswith(KEPT) or bool(NEVER.search(decorators))
            tests[name] = tests.get(name, True) and never
        total[key(rel)] += len(tests)
        attainable[key(rel)] += sum(not never for never in tests.values())

    passing: Counter = Counter()
    for line in set(PASSING.read_text(encoding="utf-8").split()):
        passing[key(line.split("::")[0])] += 1

    def pct(k):
        return 100 * passing[k] / attainable[k] if attainable[k] else 100.0

    rows = sorted(total, key=lambda k: (-pct(k), k))
    if by_file:
        rows = [k for k in rows if passing[k]]
    width = max(len(k) for k in rows + ["module"])
    head = f"{'module':<{width}}  {'passing':>7}  {'attainable':>10}  {'total':>6}  {'%':>5}"
    print(head)
    print("-" * len(head))
    for k in rows:
        print(
            f"{k:<{width}}  {passing[k]:>7}  {attainable[k]:>10}  {total[k]:>6}  {pct(k):>5.1f}"
        )
    n, a, t = sum(passing.values()), sum(attainable.values()), sum(total.values())
    print("-" * len(head))
    print(f"{'all of SymPy':<{width}}  {n:>7}  {a:>10}  {t:>6}  {100 * n / a:>5.1f}")
    print(
        "% is of attainable tests: not @XFAIL/@tooslow/@skip/@SKIP, not external/ or testing/."
    )


if __name__ == "__main__":
    main()
