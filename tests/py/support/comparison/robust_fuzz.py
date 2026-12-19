"""Robustness fuzzing: random expressions and methods, bela against SymPy.

A *case* is a program (a nested tuple, independent of library) and a method
name. ``run_case`` builds the program with one library and calls the method,
returning an outcome: ``("ok", text)`` or ``("err", exception type name)``.

``worker`` runs cases read as JSON lines from stdin, one at a time, writing a
line when SymPy is done (with its time) and another with both outcomes, so a
driver can tell crashes and hangs apart and blame the right case.
"""

from __future__ import annotations

import json
import random
import sys
import time

FUNCS1 = [
    "sin",
    "cos",
    "tan",
    "cot",
    "sec",
    "csc",
    "asin",
    "acos",
    "atan",
    "acot",
    "asec",
    "acsc",
    "sinh",
    "cosh",
    "tanh",
    "coth",
    "sech",
    "csch",
    "asinh",
    "acosh",
    "atanh",
    "acoth",
    "asech",
    "acsch",
    "exp",
    "log",
    "sqrt",
    "cbrt",
    "Abs",
    "sign",
    "re",
    "im",
    "arg",
    "conjugate",
    "floor",
    "ceiling",
    "frac",
    "Heaviside",
    "DiracDelta",
    "gamma",
    "loggamma",
    "digamma",
    "factorial",
    "factorial2",
    "harmonic",
    "zeta",
    "fibonacci",
    "lucas",
    "catalan",
    "bernoulli",
    "euler",
    "primepi",
    "totient",
    "partition",
    "tribonacci",
]

FUNCS2 = [
    "atan2",
    "log",
    "root",
    "polygamma",
    "beta",
    "binomial",
    "rf",
    "ff",
    "Mod",
    "Min",
    "Max",
    "zeta",
    "harmonic",
    "chebyshevt",
    "legendre",
    "hermite",
    "laguerre",
]

CONSTS = ["I", "pi", "E", "oo", "-oo", "zoo", "nan", "EulerGamma", "GoldenRatio"]

SYMS = [
    ("x", {}),
    ("y", {}),
    ("p", {"positive": True}),
    ("n", {"negative": True}),
    ("r", {"real": True}),
    ("k", {"integer": True}),
    ("m", {"nonnegative": True, "integer": True}),
    ("q", {"rational": True, "nonzero": True}),
    ("c", {"complex": True, "finite": True}),
    ("z0", {"zero": True}),
    ("w", {"extended_real": True, "infinite": True}),
]

RELS = ["Lt", "Le", "Gt", "Ge", "Eq", "Ne"]

ASSUMPTIONS = [
    "is_zero",
    "is_positive",
    "is_negative",
    "is_nonnegative",
    "is_real",
    "is_extended_real",
    "is_integer",
    "is_rational",
    "is_irrational",
    "is_algebraic",
    "is_transcendental",
    "is_finite",
    "is_infinite",
    "is_imaginary",
    "is_complex",
    "is_even",
    "is_odd",
    "is_prime",
    "is_composite",
    "is_extended_positive",
    "is_nonzero",
]

METHODS = [
    "build",
    "str",
    "srepr",
    "latex",
    "pretty",
    "expand",
    "simplify",
    "subs",
    "diff",
    "series",
    "evalf",
    "N",
    "assume",
    "factor",
    "together",
    "cancel",
    "nsimplify",
    "limit",
    "limit_oo",
    "free_symbols",
    "as_real_imag",
    "doit",
    "trigsimp",
    "powsimp",
    "expand_complex",
    "hash_eq",
]


def leaf(rng: random.Random):
    r = rng.random()
    if r < 0.3:
        return ("sym", rng.choice(SYMS[:3] if rng.random() < 0.5 else SYMS)[0])
    if r < 0.5:
        return ("int", rng.choice([-3, -2, -1, 0, 1, 2, 3, 4, 7, 100]))
    if r < 0.6:
        return ("rat", rng.choice([1, -1, 3, -5]), rng.choice([2, 3, 7]))
    if r < 0.7:
        return ("float", rng.choice(["0.5", "-1.25", "2.0", "1e-30", "3.14159"]))
    return ("const", rng.choice(CONSTS))


def program(rng: random.Random, depth: int, top: bool = True):
    """A random expression as a nested tuple; at the top, possibly a
    relational or a boolean (rarely below, where SymPy mostly raises)."""
    if depth <= 0 or rng.random() < 0.25:
        return leaf(rng)
    ops = ["add", "mul", "sub", "div", "pow", "neg"] + ["f1"] * 4 + ["f2", "f2", "pw"]
    if top or rng.random() < 0.05:
        ops += ["rel", "logic"]
    op = rng.choice(ops)

    def sub():
        return program(rng, depth - 1, False)

    if op == "neg":
        return ("neg", sub())
    if op == "f1":
        return ("f", rng.choice(FUNCS1), sub())
    if op == "f2":
        return ("f", rng.choice(FUNCS2), sub(), sub())
    if op == "pw":
        return ("pw", sub(), ("rel", rng.choice(RELS), sub(), sub()), sub())
    if op == "rel":
        return ("rel", rng.choice(RELS), sub(), sub())
    if op == "logic":
        a = ("rel", rng.choice(RELS), sub(), sub())
        k = rng.choice(["And", "Or", "Not", "Xor"])
        if k == "Not":
            return ("logic", k, a)
        return ("logic", k, a, ("rel", rng.choice(RELS), sub(), sub()))
    return (op, sub(), sub())


def build(p, lib):
    """Evaluate a program with a library module (``sympy_bela`` or ``sympy``)."""
    t = p[0]
    if t == "sym":
        return lib.Symbol(p[1], **dict(SYMS)[p[1]])
    if t == "int":
        return lib.Integer(p[1])
    if t == "rat":
        return lib.Rational(p[1], p[2])
    if t == "float":
        return lib.Float(p[1])
    if t == "const":
        if p[1] == "-oo":
            return -lib.oo
        return getattr(lib, p[1])
    if t == "neg":
        return -build(p[1], lib)
    if t == "f":
        return getattr(lib, p[1])(*[build(q, lib) for q in p[2:]])
    if t == "pw":
        return lib.Piecewise(
            (build(p[1], lib), build(p[2], lib)), (build(p[3], lib), True)
        )
    if t == "rel":
        return getattr(lib, p[1])(build(p[2], lib), build(p[3], lib))
    if t == "logic":
        return getattr(lib, p[1])(*[build(q, lib) for q in p[2:]])
    a, b = build(p[1], lib), build(p[2], lib)
    if t == "add":
        return a + b
    if t == "sub":
        return a - b
    if t == "mul":
        return a * b
    if t == "div":
        return a / b
    return a**b


def _text(v, lib) -> str:
    if isinstance(v, (list, tuple)):
        return "(" + ", ".join(_text(x, lib) for x in v) + ")"
    if isinstance(v, (set, frozenset)):
        return "{" + ", ".join(sorted(_text(x, lib) for x in v)) + "}"
    if hasattr(v, "args") and hasattr(v, "func"):
        return lib.srepr(v)
    return repr(v)


def apply(method: str, e, lib):
    """Call ``method`` on expression ``e``; return a comparable value."""
    x = lib.Symbol("x")
    if method == "build":
        return e
    if method == "str":
        return str(e)
    if method == "srepr":
        return lib.srepr(e)
    if method == "latex":
        return lib.latex(e)
    if method == "pretty":
        return lib.pretty(e)
    if method == "expand":
        return lib.expand(e)
    if method == "simplify":
        return lib.simplify(e)
    if method == "subs":
        return e.subs(x, lib.Integer(2)).subs(lib.Symbol("y"), lib.oo)
    if method == "diff":
        return lib.diff(e, x)
    if method == "series":
        return lib.series(e, x, 0, 3)
    if method == "evalf":
        return e.evalf()
    if method == "N":
        return lib.N(e, 30)
    if method == "assume":
        return tuple(getattr(e, a, "missing") for a in ASSUMPTIONS)
    if method == "factor":
        return lib.factor(e)
    if method == "together":
        return lib.together(e)
    if method == "cancel":
        return lib.cancel(e)
    if method == "nsimplify":
        return lib.nsimplify(e)
    if method == "limit":
        return lib.limit(e, x, 0)
    if method == "limit_oo":
        return lib.limit(e, x, lib.oo)
    if method == "free_symbols":
        return e.free_symbols
    if method == "as_real_imag":
        return e.as_real_imag()
    if method == "doit":
        return e.doit()
    if method == "trigsimp":
        return lib.trigsimp(e)
    if method == "powsimp":
        return lib.powsimp(e)
    if method == "expand_complex":
        return lib.expand_complex(e)
    if method == "hash_eq":
        return (e.__eq__(e), hash(e) == hash(e), bool(e != 0) if e.is_number else None)
    raise ValueError(method)


def run_case(prog, method, lib):
    """``("ok", text)``, or ``("err", type name)`` when building or the method raises."""
    try:
        e = build(prog, lib)
        if method != "build":
            e = apply(method, e, lib)
        return ("ok", _text(e, lib))
    except (KeyboardInterrupt, SystemExit):
        raise
    except BaseException as exc:  # noqa: BLE001 - PanicException is a BaseException
        return ("err", type(exc).__name__)


def cases(seed: int, count: int, depth: int = 3):
    """``count`` seeded random cases (program, method)."""
    rng = random.Random(seed)
    return [(program(rng, depth), rng.choice(METHODS)) for _ in range(count)]


def worker():
    """Run cases from stdin (JSON lines ``[id, program, method]``)."""
    import sympy
    import sympy_bela.sympy as sympy_bela

    def tup(p):
        return tuple(tup(q) if isinstance(q, list) else q for q in p)

    for line in sys.stdin:
        cid, prog, method = json.loads(line)
        prog = tup(prog)
        t = time.perf_counter()
        ref = run_case(prog, method, sympy)
        ts = time.perf_counter() - t
        print(json.dumps({"id": cid, "phase": "sympy", "t": ts}), flush=True)
        t = time.perf_counter()
        got = run_case(prog, method, sympy_bela)
        tr = time.perf_counter() - t
        print(
            json.dumps({"id": cid, "phase": "done", "ref": ref, "got": got, "t": tr}),
            flush=True,
        )


class Driver:
    """Feed cases to a worker subprocess, restarting it after a crash or hang."""

    def __init__(self, sympy_cap=20.0, min_hang=5.0, ratio=10.0):
        self.sympy_cap, self.min_hang, self.ratio = sympy_cap, min_hang, ratio
        self.proc = None

    def _start(self):
        import queue
        import subprocess
        import threading

        self.proc = subprocess.Popen(
            [sys.executable, __file__],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        self.lines = queue.Queue()
        out = self.proc.stdout

        def pump():
            for ln in out:
                self.lines.put(ln)
            self.lines.put(None)

        threading.Thread(target=pump, daemon=True).start()
        # Drain stderr so the worker never blocks on it.
        threading.Thread(target=self.proc.stderr.read, daemon=True).start()

    def _kill(self):
        if self.proc is not None:
            self.proc.kill()
            self.proc.wait()
            self.proc = None

    def _next(self, timeout):
        import queue

        try:
            ln = self.lines.get(timeout=timeout)
        except queue.Empty:
            return "timeout"
        return None if ln is None else json.loads(ln)

    def run(self, cid, prog, method):
        """A record ``{"kind": ..., ...}`` for one case.

        Kinds: ``ok``, ``mismatch`` (different value), ``exc`` (different
        exception), ``crash``, ``hang``, ``panic``, ``sympy-slow``.
        """
        if self.proc is None:
            self._start()
        self.proc.stdin.write(json.dumps([cid, prog, method]) + "\n")
        self.proc.stdin.flush()
        rec = {"id": cid, "prog": prog, "method": method}
        m = self._next(self.sympy_cap)
        if m == "timeout":
            self._kill()
            return {**rec, "kind": "sympy-slow"}
        if m is None:
            rc = self.proc.wait()
            self.proc = None
            return {**rec, "kind": "crash", "rc": rc, "phase": "sympy"}
        ts = m["t"]
        if ts > self.sympy_cap:
            self._kill()
            return {**rec, "kind": "sympy-slow"}
        m = self._next(max(self.min_hang, self.ratio * ts))
        if m == "timeout":
            self._kill()
            return {**rec, "kind": "hang", "sympy_t": ts}
        if m is None:
            rc = self.proc.wait()
            self.proc = None
            return {**rec, "kind": "crash", "rc": rc}
        ref, got = tuple(m["ref"]), tuple(m["got"])
        rec.update(ref=ref, got=got, sympy_t=ts, t=m["t"])
        if got == ("err", "PanicException"):
            return {**rec, "kind": "panic"}
        if ref == got:
            return {**rec, "kind": "ok"}
        if ref[0] == "err" or got[0] == "err":
            return {**rec, "kind": "exc"}
        return {**rec, "kind": "mismatch"}

    def close(self):
        if self.proc is not None:
            self.proc.stdin.close()
            self.proc.wait()
            self.proc = None


if __name__ == "__main__":
    worker()
