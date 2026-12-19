# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0"]
# ///
"""How much code lives in Python, per bela module, and how much of it is
copied from SymPy's own source.

bela is Rust with Python bindings: python/sympy_bela should hold only thin glue
(class shells calling into Rust, argument conversion, import surfaces). This
lists each module's Python code lines (no blanks or comments) and the share
of its longer lines that appear verbatim in SymPy's source, so the rewrite
can be tracked (docs/plan/rust-rewrite.md).

    uv run just/architecture/python_debt.py
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


from collections import Counter

import sympy

ROOT = Path(__file__).resolve().parents[2]
PKG = ROOT / "python" / "sympy_bela"
SYMPY = Path(sympy.__file__).parent
MIN_LEN = 25  # shorter lines (imports, `return x`) match by chance


def code_lines(path: Path) -> list[str]:
    lines = []
    for raw in path.read_text(encoding="utf-8").splitlines():
        s = raw.strip()
        if s and not s.startswith("#"):
            lines.append(s)
    return lines


def main() -> None:
    sympy_lines = set()
    for f in SYMPY.rglob("*.py"):
        if "tests" not in f.parts:
            sympy_lines.update(s for s in code_lines(f) if len(s) >= MIN_LEN)

    total: Counter = Counter()
    long_: Counter = Counter()
    copied: Counter = Counter()
    for f in PKG.rglob("*.py"):
        rel = f.relative_to(PKG)
        key = rel.parts[0].removesuffix(".py")
        for s in code_lines(f):
            total[key] += 1
            if len(s) >= MIN_LEN:
                long_[key] += 1
                copied[key] += s in sympy_lines

    rows = sorted(total, key=lambda k: -total[k])
    width = max(len(k) for k in [*rows, "module"])
    print(f"{'module':<{width}}  {'py lines':>8}  {'copied':>7}")
    print("-" * (width + 19))
    for k in rows:
        pct = 100 * copied[k] / long_[k] if long_[k] else 0.0
        print(f"{k:<{width}}  {total[k]:>8}  {pct:>6.0f}%")
    n, c, ln = sum(total.values()), sum(copied.values()), sum(long_.values())
    print("-" * (width + 19))
    print(f"{'all':<{width}}  {n:>8}  {100 * c / ln:>6.0f}%")


if __name__ == "__main__":
    main()
