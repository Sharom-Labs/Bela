# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0", "sympy_bela"]
# ///
"""Bounded replay for scalar calculus and algebra."""

import argparse
import importlib.util
import json
import os
import queue
import random
import subprocess
import sys
import threading
from dataclasses import asdict, dataclass
from time import monotonic

import sympy as S
from cert import (
    Unsupported,
    arm_on,
    ball,
    cauchy_difference,
    derivative,
    env_for,
    equal,
    polynomial_integral,
    quadrature,
)
from flint import acb, arb

OPS = (
    "integrate",
    "definite",
    "diff",
    "simplify",
    "trigsimp",
    "expand",
    "factor",
    "cancel",
    "together",
)


@dataclass(frozen=True)
class Case:
    id: str
    op: str
    text: str
    shape: str = "baseline"
    bounds: tuple = ("1", "2")
    seed: int = 0

    def symbols(self, m):
        return {
            "x": m.Symbol("x", positive=True)
            if self.shape == "mixed"
            else m.Symbol("x"),
            "z": m.Symbol("z", positive=True),
            "a": m.Symbol("a"),
            "b": m.Symbol("b"),
            "n": m.Symbol("n", negative=True),
            "p": m.Symbol("p", positive=True),
            "h": m.Function("h"),
        }

    def source(self, m):
        return eval(self.text, vars(m) | self.symbols(m))  # local trusted fixture data

    def concrete(self, m):
        f = self.source(m)
        if self.shape == "mixed":
            u, v = m.symbols("u v")
            lam = m.Lambda((u, v), u**3 * v**5 + m.sin(u * v))
            return f.subs(self.symbols(m)["h"], lam)
        return f

    def produce(self, m):
        f = self.source(m)
        ns = self.symbols(m)
        x = ns["x"]
        if self.op == "definite":
            return m.integrate(f, (x, *[m.Rational(k) for k in self.bounds]))
        if self.op == "integrate":
            return m.integrate(f, x)
        if self.op == "diff":
            if self.shape != "mixed":
                return m.diff(f, x)
            u, v = m.symbols("u v")
            raw = m.diff(f, ns["z"], x)
            return raw.subs(
                ns["h"], m.Lambda((u, v), u**3 * v**5 + m.sin(u * v))
            ).doit()
        return getattr(m, self.op)(f)


def controls():
    return [
        Case("logpower", "integrate", "log(x**x)", "logpower"),
        Case("degenerate", "integrate", "x*exp(a+b*x)", "degenerate"),
        Case("factorial", "simplify", "ff(zoo*(n+S.Half),1+sqrt(p))", "factorial"),
        Case("mixed", "diff", "h(sqrt(z),sqrt(x))", "mixed"),
        Case("lost-pole", "integrate", "cot(p)/(x-2)-2401", "lost-pole"),
    ]


def baseline(seed, size):
    r = random.Random(seed)
    for i in range(size):
        op = OPS[i % len(OPS)]
        a, b, c = r.sample(range(1, 24), 3)
        forms = {
            "integrate": f"{a}*x**2+{b}*sin(x)",
            "definite": f"{a}*x**2-{b}",
            "diff": f"exp({a}*x)+{b}*x**3",
            "simplify": f"(x**2-{a * a})/(x-{a})",
            "trigsimp": f"{b}*(sin({a}*x)**2+cos({a}*x)**2)",
            "expand": f"(x+{a})**3",
            "factor": f"x**2+{a + b}*x+{a * b}",
            "cancel": f"(x**2-{a * a})/(x-{a})",
            "together": f"1/(x+{a})+{c}/(x-{b})",
        }
        yield Case(f"base-{seed}-{i:04}", op, forms[op], seed=r.getrandbits(32))


def points(c):
    r = random.Random(c.seed)
    X = S.Rational
    yield {
        "x": X(123, 55) + S.I * X(164, 55),
        "z": X(3, 2),
        "a": 1,
        "b": 1,
        "p": S.pi / 4,
        "n": -2,
    }
    for x in [
        X(5, 3),
        X(3),
        -X(29, 11),
        X(7, 4) + S.I / 2,
        *[
            X(r.randint(-12, 12), 7) + S.I * X(r.choice((-5, 3, 7)), 11)
            for _ in range(3)
        ],
    ]:
        for b in [0, 1] if c.shape == "degenerate" else [1]:
            yield {"x": x, "z": X(3, 2), "a": 1, "b": b, "p": S.pi / 4, "n": -2}


def verify(c, value):
    x = c.symbols(S)["x"]
    f = c.concrete(S)
    if value.has(S.Integral, S.Derivative) and c.shape != "mixed":
        return "declined", "unevaluated operation"
    if c.shape == "factorial":
        for m in (2, 3, 4):
            mapping = {c.symbols(S)["n"]: -2, c.symbols(S)["p"]: (m - 1) ** 2}
            image = value.subs(mapping, simultaneous=True)
            if image != S.zoo:
                return (
                    "wrong",
                    f"monic factorial polynomial has sphere pole at n=-2, order={m}; got {image}",
                )
        if value == f:
            return "exact", "identity; retained extended factorial"
        return "unresolved", "tested factorial specializations only"
    if c.op == "definite":
        lo, hi = map(S.Rational, c.bounds)
        expected = quadrature(f, x, lo, hi)
        result = ball(value, {})
        if not expected.overlaps(result):
            return "wrong", f"quadrature {expected} excludes {result}"
        try:
            if equal(polynomial_integral(f, x, lo, hi), value):
                return "exact", "polynomial moments and certified quadrature"
        except (S.PolynomialError, S.polys.polyerrors.CoercionFailed):
            pass
        return "enclosed", f"quadrature {expected} overlaps candidate"
    formal = None
    if c.op == "integrate":
        try:
            formal = derivative(value, x)
        except Unsupported:
            pass
        if formal is not None and equal(f, formal):
            return "exact", "formal differentiation and exact normal form"
    elif c.op not in ("diff",) and equal(f, value):
        return "exact", "exact normal form on the defined domain"
    supported = 0
    for p in points(c):
        ns = c.symbols(S)
        env = env_for({ns[k]: v for k, v in p.items() if k != "h"})
        try:
            if c.op == "integrate":
                # Specialize parameters but not x before differentiating.
                # In particular, choose the b=0 arm before any a+b*x terms
                # are evaluated. The stencil rejects boxes crossing cuts.
                actual = value.subs(
                    {ns[k]: v for k, v in p.items() if k != "x"}, simultaneous=True
                )
                sample_f = f
                if p["x"].is_real is True and (
                    actual.func == S.Piecewise or f.func == S.Piecewise
                ):
                    # Freeze only guards certified on an open real neighborhood;
                    # the chosen arm can then be extended analytically for Cauchy.
                    real_box = env | {x: env[x] + acb(arb(0, "0.001"))}
                    actual = arm_on(actual, real_box)
                    sample_f = arm_on(f, real_box)
                got = cauchy_difference(actual, (x,), env)
                want = ball(sample_f, env)
            elif c.op == "diff":
                if c.shape == "mixed" and p["x"].is_positive is not True:
                    continue
                want = cauchy_difference(
                    f, (ns["z"], x) if c.shape == "mixed" else (x,), env
                )
                leaked = value.free_symbols - f.free_symbols
                if leaked:
                    return (
                        "wrong",
                        f"derivative leaked free variables {sorted(map(str, leaked))} at certified stencil {p}",
                    )
                got = ball(value, env)
            else:
                want, got = ball(f, env), ball(value, env)
            if not want.overlaps(got):
                return "wrong", f"at {p}: {want} excludes {got}"
            supported += 1
        except Unsupported:
            continue
    if c.op == "diff" and supported:
        try:
            expected = derivative(f, x)
            if c.shape == "mixed":
                expected = derivative(expected, c.symbols(S)["z"])
            if equal(expected, value):
                return (
                    "exact",
                    f"finite-difference enclosures at {supported} points plus exact derivative",
                )
        except Unsupported:
            pass
    return (
        "enclosed" if supported else "unresolved"
    ), f"{supported} certified point enclosures (not identity proof)"


def installed():
    extension = os.environ.get("BELA_HUNT_EXTENSION")
    if extension:
        name = "sympy_bela._sympy_bela"
        spec = importlib.util.spec_from_file_location(name, extension)
        module = importlib.util.module_from_spec(spec)
        sys.modules[name] = module
        spec.loader.exec_module(module)
    import sympy_bela.sympy as sympy_bela

    return sympy_bela


def replay(c, R):
    row = {"case": asdict(c)}
    for m in (R, S):
        try:
            raw = c.produce(m)
            value = raw if m is S else S.sympify(R.srepr(raw))
        except Exception as e:  # noqa: BLE001 - producer failures are data
            row[m.__name__.removesuffix(".sympy")] = {
                "verdict": "exception",
                "evidence": f"{type(e).__name__}: {e}",
            }
            continue
        try:
            verdict, evidence = verify(c, value)
        except (Unsupported, ValueError, TypeError, AttributeError) as e:
            verdict, evidence = "unresolved", f"{type(e).__name__}: {e}"
        row[m.__name__.removesuffix(".sympy")] = {
            "verdict": verdict,
            "evidence": evidence,
            "value": str(raw),
        }
    return row


class Worker:
    def __init__(self, history):
        self.q = queue.Queue()
        env = {k: v for k, v in os.environ.items() if k != "BELA_BUILD_PRIORITY"}
        if history:
            env.update(
                {
                    f"BELA_HUNT2_{k}": "1"
                    for k in ("LOGPOWER", "DEGENERATE", "FACTORIAL", "MIXED")
                }
            )
        self.p = subprocess.Popen(
            [sys.executable, __file__, "--worker", *(["--history"] if history else [])],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            env=env,
        )
        threading.Thread(target=self.read, daemon=True).start()
        if (self.q.get(timeout=30) or "").strip() != "ready":
            raise RuntimeError("worker failed to start")

    def read(self):
        for line in self.p.stdout:
            self.q.put(line)
        self.q.put(None)

    def run(self, c, deadline):
        self.p.stdin.write(json.dumps(asdict(c)) + "\n")
        self.p.stdin.flush()
        response = self.q.get(timeout=deadline)
        if response is None:
            raise EOFError("worker exited")
        return json.loads(response)

    def close(self):
        if self.p.poll() is None:
            self.p.kill()
        self.p.wait()
        self.p.stdin.close()
        self.p.stdout.close()


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--worker", action="store_true")
    p.add_argument("--history", action="store_true")
    p.add_argument("--controls", action="store_true")
    p.add_argument("--hard", action="store_true")
    p.add_argument("--size", type=int, default=5000)
    p.add_argument("--seed", type=int, default=2819)
    p.add_argument("--deadline", type=float, default=2)
    p.add_argument("--budget", type=int, default=2700)
    p.add_argument("--audit", action="store_true")
    a = p.parse_args()
    if S.__version__ != "1.14.0":
        raise RuntimeError("wrong reference version")
    if a.worker:
        R = installed()
        print("ready", flush=True)
        for line in sys.stdin:
            print(json.dumps(replay(Case(**json.loads(line)), R)), flush=True)
        return
    if a.audit:
        from audit import audit

        print(json.dumps(audit()))
        return
    cases = controls() if a.controls else baseline(a.seed, a.size)
    if a.hard:
        from generate import hard

        cases = hard(a.seed, a.size)
    start = monotonic()
    w = None
    try:
        for c in cases:
            if monotonic() - start >= a.budget:
                raise TimeoutError("campaign budget")
            if w is None:
                w = Worker(a.history)
            try:
                row = w.run(c, a.deadline)
            except (queue.Empty, EOFError, BrokenPipeError) as e:
                w.close()
                w = None
                row = {"case": asdict(c), "timeout": type(e).__name__}
            print(json.dumps(row), flush=True)
    finally:
        if w is not None:
            w.close()
    print(json.dumps({"wall_s": monotonic() - start}), file=sys.stderr)


if __name__ == "__main__":
    main()
