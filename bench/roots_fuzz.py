"""Compare bela's ``roots`` with SymPy's on random univariate polynomials.

Each case is a random polynomial (products of small factors, binomials,
cyclotomic-like and dense polynomials, sometimes with a symbolic
coefficient), written as a string and parsed by both libraries. The results
must have the same ``srepr`` (or raise the same kind of error). Unsupported
inputs (bela raises ``NotImplementedError``) and SymPy timeouts are counted
separately; SymPy runs in a child process that is killed on timeout.

Usage: uv run bench/roots_fuzz.py [--cases N] [--seed S] [--show K]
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


def coeff(rng: random.Random) -> str:
    if FLOATS and rng.random() < 0.3:
        return rng.choice(["0.5", "-1.5", "2.0", "0.1", "3.25"])
    r = rng.random()
    if r < 0.6:
        return str(rng.choice([-3, -2, -1, 1, 1, 2, 3, 4, 5]))
    if r < 0.85:
        return f"({rng.choice([-3, -1, 1, 2, 5])}/{rng.choice([2, 3, 4])})"
    return rng.choice(["a", "2*a", "(a + 1)", "b"])


def factor(rng: random.Random) -> str:
    kind = rng.random()
    if kind < 0.45:
        return f"(x - {coeff(rng)})"
    if kind < 0.75:
        return f"({coeff(rng)}*x**2 + {coeff(rng)}*x + {coeff(rng)})"
    if kind < 0.9:
        return f"(x**{rng.randint(2, 6)} - {coeff(rng)})"
    return f"({coeff(rng)}*x**3 + {coeff(rng)}*x + {coeff(rng)})"


def case(rng: random.Random) -> tuple[str, dict]:
    r = rng.random()
    if r < 0.5:
        e = "*".join(factor(rng) for _ in range(rng.randint(1, 3)))
        if rng.random() < 0.2:
            e = f"x**{rng.randint(1, 2)}*{e}"
    elif r < 0.8:
        n = rng.randint(1, 4)
        e = " + ".join(f"{coeff(rng)}*x**{i}" for i in range(n + 1))
    else:
        e = f"x**{rng.randint(2, 12)} - {coeff(rng)}"
    kw = rng.choice(
        [
            {},
            {},
            {},
            {"multiple": True},
            {"filter": "R"},
            {"filter": "Q"},
            {"trig": True},
            {"cubics": False},
        ]
    )
    if rng.random() < 0.3:
        kw["_expand"] = True
    return e, kw


def run(lib, src, kw):
    kw = dict(kw)
    try:
        x = lib.Symbol("x")
        e = lib.sympify(src)
        if kw.pop("_expand", False):
            e = lib.expand(e)
        r = lib.roots(e, x, **kw)
    except NotImplementedError:
        return "unsupported"
    except Exception as e:  # noqa: BLE001 - the error kind is compared
        return f"error:{type(e).__name__}"
    if isinstance(r, dict):
        return repr([(lib.srepr(k), v) for k, v in r.items()])
    return repr([lib.srepr(k) for k in r])


class SympyWorker:
    """Runs SymPy in a child process, so a slow case can be killed."""

    def __init__(self):
        self._start()

    def _start(self):
        self.conn, child = mp.Pipe()
        self.proc = mp.Process(target=_serve, args=(child,), daemon=True)
        self.proc.start()

    def call(self, src, kw, timeout):
        self.conn.send((src, kw))
        if self.conn.poll(timeout):
            return self.conn.recv()
        self.proc.kill()
        self.proc.join()
        self._start()
        return None


def _serve(conn):
    while True:
        src, kw = conn.recv()
        conn.send(run(sympy, src, kw))


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cases", type=int, default=500)
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--show", type=int, default=8)
    ap.add_argument("--timeout", type=float, default=10.0)
    ap.add_argument("--trace", action="store_true", help="log each case to stderr")
    ap.add_argument("--floats", action="store_true", help="also use Float coefficients")
    args = ap.parse_args()
    global FLOATS
    FLOATS = args.floats
    rng = random.Random(args.seed)
    worker = SympyWorker()
    stats: Counter = Counter()
    shown = []
    for _ in range(args.cases):
        src, kw = case(rng)
        want = worker.call(src, kw, args.timeout)
        if want is None:
            stats["sympy timeout"] += 1
            continue
        if args.trace:
            print(src, kw, file=sys.stderr, flush=True)
        got = run(s, src, kw)
        if got == "unsupported":
            stats["unsupported"] += 1
        elif got == want:
            stats["same"] += 1
        else:
            stats["different"] += 1
            if len(shown) < args.show:
                shown.append((src, kw, want, got))
    print(", ".join(f"{k} {v}" for k, v in sorted(stats.items())), f"/ {args.cases}")
    for src, kw, want, got in shown:
        print(f"\nroots({src}, {kw})\n  sympy: {want[:400]}\n  sympy_bela: {got[:400]}")


if __name__ == "__main__":
    main()
