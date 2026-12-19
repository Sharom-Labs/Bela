# /// script
# requires-python = ">=3.12"
# ///
"""List the `<cls>.fdiff(receiver, argindex)` calls where bela and SymPy differ.

    uv run --no-sync python just/architecture/fdiff_receiver_scan.py [--out scan.json]

SymPy's `fdiff` bodies read `self.args` whatever the receiver's class, so
`polygamma.fdiff(x + y, 2)` is `polygamma(x + 1, y)`. For every `.fdiff`
operation of the shared table, each receiver below and argindex 1-3 are
called through the owning class in both libraries (each class in its own
subprocess, 120 s limit) and the differing outcomes (repr, or the exception
class) are listed per class. Work list for porting the bodies to
`ops::foreign_receiver` (docs/notes/fuzz-table-2026-11-17.md, pass 10).
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import importlib
import json
import subprocess

RECEIVERS = [
    "x + y",
    "2*x*y",
    "x**3",
    "sin(x)",
    "S(2)",
    "S.Half",
    "x",
    "Rational(2, 3)",
    "oo",
    "nan",
    "zoo",
    "I",
    "pi",
    "exp(x)",
    "-x",
    "x - 1",
    "Abs(x)",
    "log(x)",
    "besselj(x, y)",
    "polygamma(x, y)",
    "zeta(x, y)",
    "Function('f')(x, y)",
    "hyper((x,), (y,), 2)",
    "jacobi(x, y, 2, 3)",
]


def outcome(lib, home, src, k):
    parts = home.split(".")[1:]
    owner = getattr(
        importlib.import_module(f"{lib.__name__}.{'.'.join(parts[:-2])}"), parts[-2]
    )
    x, y = lib.symbols("x y")
    receiver = eval(src, vars(lib) | {"x": x, "y": y})
    try:
        return repr(getattr(owner, parts[-1])(receiver, k))
    except Exception as e:  # noqa: BLE001 - the exception class is the outcome
        return type(e).__name__


def child(home):
    import sympy
    import sympy_bela.sympy as sympy_bela

    diffs = []
    for src in RECEIVERS:
        for k in (1, 2, 3):
            a, b = outcome(sympy, home, src, k), outcome(sympy_bela, home, src, k)
            if a != b:
                diffs.append([src, k, a[:200], b[:200]])
    print(json.dumps(diffs))


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--out", default="fdiff_receiver_scan.json")
    ap.add_argument("--child", help=argparse.SUPPRESS)
    args = ap.parse_args()
    if args.child:
        return child(args.child)
    import sympy_bela

    homes = sorted(h for n, h, _ in sympy_bela._sympy_bela._native_ops() if n.endswith(".fdiff"))
    result, total = {}, 0
    for home in homes:
        try:
            p = subprocess.run(
                [sys.executable, __file__, "--child", home],
                capture_output=True,
                text=True,
                timeout=120,
                check=False,
                encoding="utf-8",
            )
            r = json.loads(p.stdout) if p.returncode == 0 else f"exit {p.returncode}"
        except subprocess.TimeoutExpired:
            r = "timeout"
        result[home] = r
        n = len(r) if isinstance(r, list) else r
        total += n if isinstance(n, int) else 0
        print(f"{home}: {n}", flush=True)
    with open(args.out, "w", encoding="utf-8") as f:
        json.dump(result, f, indent=1)
    print(f"{total} differing calls; details in {args.out}")


if __name__ == "__main__":
    main()
