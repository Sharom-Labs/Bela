"""Compare bela's dense matrices with SymPy's on random small matrices.

Each case is a random matrix (integer, rational, symbolic or mixed entries,
sometimes with zeros or floats) and an operation (products, powers,
determinants by each method, inverses, row reduction, null spaces,
characteristic polynomials, ...), written as a string and evaluated by both
libraries. The results must have the same ``srepr`` (or raise the same
kind of error). Unsupported inputs (bela raises ``NotImplementedError``)
and SymPy timeouts are counted separately; SymPy runs in a child process
that is killed on timeout.

Usage: uv run bench/matrix_fuzz.py [--cases N] [--seed S] [--show K]
"""

from __future__ import annotations

import argparse
import multiprocessing as mp
import random
import sys
from collections import Counter

import sympy
import sympy_bela.sympy as s

FLOATS = False

OPS = [
    "M*M",
    "M*M.T",
    "M + M.T",
    "M - 2*M.T",
    "x*M",
    "M/2",
    "M**2",
    "M**3",
    "M**-1",
    "M.det()",
    "M.det()",
    "M.det(method='berkowitz')",
    "M.det(method='lu')",
    "M.det(method='bird')",
    "M.det(method='laplace')",
    "M.inv()",
    "M.inv()",
    "M.inv(method='GE')",
    "M.inv(method='ADJ')",
    "M.adjugate()",
    "M.rref()",
    "M.rref()",
    "M.echelon_form()",
    "M.rank()",
    "M.nullspace()",
    "M.columnspace()",
    "M.charpoly()",
    "M.trace()",
    "M.multiply_elementwise(M.T)",
    "M.cofactor_matrix()",
    "M**4",
    "M.T*M*M",
    "M.rowspace()",
    "M.LUdecomposition()",
    "M.LUsolve(M.T.col(0))",
    "M.inv(method='LU')",
    "M.det(method='domain-ge')",
    "M.pow(3, method='multiply')",
    "M.adjugate(method='bareiss')",
    "M.is_symmetric()",
    "M.is_zero_matrix",
    "M.rref(normalize_last=False)",
    "M.eigenvals()",
    "M.eigenvals(multiple=True)",
    "M.eigenvects()",
    "M.eigenvects()",
    "M.is_diagonalizable()",
    "M.jordan_form()",
    "(M*M.T).cholesky(hermitian=False)",
    "(M*M.T).LDLdecomposition(hermitian=False)",
    "M.QRdecomposition()",
    "M.pinv()",
    "M.strongly_connected_components()",
]


def entry(rng: random.Random, kind: str) -> str:
    r = rng.random()
    if r < 0.25:
        return "0"
    if kind == "int" or (kind == "mixed" and r < 0.55):
        return str(rng.randint(-5, 6))
    if kind == "rat" or (kind == "mixed" and r < 0.65):
        return f"Rational({rng.randint(-5, 6)}, {rng.randint(1, 4)})"
    if kind == "exotic" and r < 0.6:
        return rng.choice(
            [
                "sqrt(2)",
                "I",
                "sin(x)",
                "exp(y)",
                "pi",
                "1 + I",
                "x/2",
                "1/x",
                "x/(y + 1)",
            ]
        )
    if FLOATS and r < 0.75:
        return rng.choice(["0.5", "-1.5", "2.0", "0.25", "3.75"])
    return rng.choice(
        ["x", "y", "2*x", "x + 1", "x*y", "x**2", "-y", "x - y", "z", "3", "1"]
    )


def case(rng: random.Random) -> str:
    n = rng.choice([1, 2, 2, 3, 3, 3, 4, 4, 5])
    m = n if rng.random() < 0.85 else rng.choice([1, 2, 3, 4])
    kind = rng.choice(["int", "rat", "sym", "mixed", "mixed", "exotic"])
    rows = [[entry(rng, kind) for _ in range(m)] for _ in range(n)]
    mat = "Matrix([" + ", ".join("[" + ", ".join(r) + "]" for r in rows) + "])"
    op = rng.choice(OPS)
    return op.replace("M", mat)


def describe(lib, r):
    if hasattr(r, "all_coeffs") and hasattr(r, "gens"):
        return ("poly", str(r))
    if isinstance(r, (list, tuple)):
        return [describe(lib, e) for e in r]
    if isinstance(r, (bool, int)):
        return r
    return lib.srepr(r)


def run(lib, src):
    ns = {k: getattr(lib, k) for k in dir(lib) if not k.startswith("_")}
    ns["x"], ns["y"], ns["z"] = lib.symbols("x y z")
    try:
        r = eval(src, ns)
    except NotImplementedError:
        return "unsupported"
    except Exception as e:  # noqa: BLE001 - the error kind is compared
        return f"error:{type(e).__name__}"
    return repr(describe(lib, r))


class SympyWorker:
    """Runs SymPy in a child process, so a slow case can be killed."""

    def __init__(self):
        self._start()

    def _start(self):
        self.conn, child = mp.Pipe()
        self.proc = mp.Process(target=_serve, args=(child,), daemon=True)
        self.proc.start()

    def call(self, src, timeout):
        self.conn.send(src)
        if self.conn.poll(timeout):
            return self.conn.recv()
        self.proc.kill()
        self.proc.join()
        self._start()
        return None


def _serve(conn):
    while True:
        src = conn.recv()
        conn.send(run(sympy, src))


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cases", type=int, default=500)
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--show", type=int, default=8)
    ap.add_argument("--timeout", type=float, default=10.0)
    ap.add_argument("--trace", action="store_true", help="log each case to stderr")
    ap.add_argument("--floats", action="store_true", help="also use Float entries")
    args = ap.parse_args()
    global FLOATS
    FLOATS = args.floats
    rng = random.Random(args.seed)
    worker = SympyWorker()
    stats: Counter = Counter()
    shown = []
    for _ in range(args.cases):
        src = case(rng)
        want = worker.call(src, args.timeout)
        if want is None:
            stats["sympy timeout"] += 1
            continue
        if args.trace:
            print(src, file=sys.stderr, flush=True)
        got = run(s, src)
        if got == "unsupported":
            stats["unsupported"] += 1
        elif got == want:
            stats["same"] += 1
        else:
            stats["different"] += 1
            if len(shown) < args.show:
                shown.append((src, want, got))
    for src, want, got in shown:
        print(f"{src}\n  sympy: {want}\n  sympy_bela: {got}\n")
    print(dict(stats))


if __name__ == "__main__":
    main()
