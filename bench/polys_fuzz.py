"""Compare bela's polynomial functions with SymPy's on random inputs.

Each case is a random polynomial or rational expression, written as a
string and parsed by both libraries; ``factor``, ``factor_list``, ``sqf``,
``sqf_list``, ``gcd``, ``lcm``, ``cancel`` and ``together`` must give the same
``srepr`` (or raise the same kind of error). Unsupported inputs (bela raises
``NotImplementedError``) and SymPy timeouts are counted separately.

Usage: uv run bench/polys_fuzz.py [--cases N] [--seed S] [--show K]
"""

from __future__ import annotations

import argparse
import multiprocessing as mp
import random
import sys
from collections import Counter

import sympy
import sympy_bela.sympy as s

VARS = ["x", "y", "z"]
ATOMS = ["x", "y", "z", "sin(x)", "exp(y)", "sqrt(2)", "pi", "1/x", "sqrt(x)", "I"]


FLOATS = False


def coeff(rng: random.Random) -> str:
    if FLOATS and rng.random() < 0.2:
        return (
            f"({rng.choice(['1.5', '0.25', '-2.0', '0.1', '3.0', '-0.75', '2.5e-3'])})"
        )
    r = rng.random()
    if r < 0.6:
        return str(rng.choice([1, 1, 1, 2, -1, -2, 3, 4, 6, -12]))
    if r < 0.85:
        return f"({rng.randint(-9, 9)}/{rng.randint(1, 7)})"
    return str(rng.randint(-(10**12), 10**12))


def monomial(rng: random.Random, atoms: list[str]) -> str:
    parts = [coeff(rng)]
    for _ in range(rng.randint(0, 3)):
        a = rng.choice(atoms)
        e = rng.choice([1, 1, 1, 2, 3])
        parts.append(a if e == 1 else f"({a})**{e}")
    return "*".join(parts)


def poly(rng: random.Random, atoms: list[str]) -> str:
    return (
        "(" + " + ".join(monomial(rng, atoms) for _ in range(rng.randint(1, 4))) + ")"
    )


def product(rng: random.Random, atoms: list[str]) -> str:
    fs = []
    for _ in range(rng.randint(1, 3)):
        p = poly(rng, atoms)
        e = rng.choice([1, 1, 1, 2, 3])
        fs.append(p if e == 1 else f"{p}**{e}")
    return "*".join(fs)


def case(rng: random.Random) -> tuple[str, str]:
    atoms = VARS[: rng.randint(1, 3)]
    if rng.random() < 0.25:
        atoms = atoms + [rng.choice(ATOMS[3:])]
    a = product(rng, atoms)
    r = rng.random()
    if r < 0.35:
        a = f"{a}/({product(rng, atoms)})"
    elif r < 0.5:
        a = f"{a} + {product(rng, atoms)}/({product(rng, atoms)})"
    common = product(rng, atoms)
    b = f"({product(rng, atoms)})*({common})"
    if rng.random() < 0.5:
        a = f"({a})*({common})"
    return a, b


def run(fn, *args):
    try:
        r = fn(*args)
    except NotImplementedError:
        return "unsupported"
    except Exception as e:  # noqa: BLE001 - the error kind is compared
        return f"error:{type(e).__name__}"
    if isinstance(r, tuple):
        return repr(tuple(_srepr(x) for x in r))
    return _srepr(r)


def _srepr(x):
    if isinstance(x, list):
        return [_srepr(i) for i in x]
    if isinstance(x, tuple):
        return tuple(_srepr(i) for i in x)
    if isinstance(x, s.Basic):
        return s.srepr(x)
    if isinstance(x, sympy.Basic):
        return sympy.srepr(x)
    return repr(x)


class SympyWorker:
    """Runs SymPy calls in a child process, so a call stuck in C code (where
    no signal handler can interrupt it) can be killed."""

    def __init__(self):
        self.proc = None
        self._start()

    def _start(self):
        self.conn, child = mp.Pipe()
        self.proc = mp.Process(target=_serve, args=(child,), daemon=True)
        self.proc.start()

    def call(self, op, inputs, timeout):
        self.conn.send((op, inputs))
        if self.conn.poll(timeout):
            return self.conn.recv()
        self.proc.kill()
        self.proc.join()
        self._start()
        return None


def _serve(conn):
    while True:
        op, inputs = conn.recv()
        conn.send(run(OPS[op][2], *map(sympy.sympify, inputs)))


OPS = {
    "factor": (1, s.factor, sympy.factor),
    "factor_list": (1, s.factor_list, sympy.factor_list),
    "sqf": (1, s.sqf, sympy.sqf),
    "sqf_list": (1, s.sqf_list, sympy.sqf_list),
    "cancel": (1, s.cancel, sympy.cancel),
    "together": (1, s.together, sympy.together),
    "gcd": (2, s.gcd, sympy.gcd),
    "lcm": (2, s.lcm, sympy.lcm),
}


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cases", type=int, default=300)
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--show", type=int, default=5)
    ap.add_argument("--timeout", type=float, default=5.0)
    ap.add_argument("--floats", action="store_true", help="also use Float coefficients")
    ap.add_argument(
        "--trace", action="store_true", help="log each sympy_bela call to stderr"
    )
    args = ap.parse_args()
    global FLOATS
    FLOATS = args.floats
    rng = random.Random(args.seed)
    worker = SympyWorker()
    stats: dict[str, Counter] = {op: Counter() for op in OPS}
    shown: dict[str, list] = {op: [] for op in OPS}
    for _ in range(args.cases):
        a, b = case(rng)
        gens = rng.choice([(), (), ("x",), ("x", "y")])
        for op, (arity, mine, _) in OPS.items():
            if op == "together" and gens:
                continue
            inputs = ((a,) if arity == 1 else (a, b)) + gens
            want = worker.call(op, inputs, args.timeout)
            if want is None:
                stats[op]["sympy timeout"] += 1
                continue
            if args.trace:
                print(f"{op}{inputs}", file=sys.stderr, flush=True)
            got = run(mine, *map(s.sympify, inputs))
            if got == "unsupported":
                stats[op]["unsupported"] += 1
            elif got == want:
                stats[op]["same"] += 1
            else:
                stats[op]["different"] += 1
                if len(shown[op]) < args.show:
                    shown[op].append((inputs, want, got))
    for op, c in stats.items():
        total = sum(c.values())
        print(
            f"{op:12} "
            + ", ".join(f"{k} {v}" for k, v in sorted(c.items()))
            + f" / {total}"
        )
    for op, cases in shown.items():
        for inputs, want, got in cases:
            print(f"\n{op}{inputs}\n  sympy: {want}\n  sympy_bela: {got}")


if __name__ == "__main__":
    main()
