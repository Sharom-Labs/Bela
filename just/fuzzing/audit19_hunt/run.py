# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""Seeded, independently certified parameter fibers. No producer calls in the oracle."""

import argparse
import importlib.util
import os
import queue
import random
import sys
from collections import Counter
from pathlib import Path
from time import monotonic

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from just.fuzzing.hunt15_hunt.run import native_solve, producer_backend
from just.fuzzing.hunt_guard.import_rows import dumps
from just.fuzzing.hunt_guard.replay import Worker

SEED = 190031
MODELS = {
    "integrals": (
        "exp_finite",
        "exp_infinite",
        "power",
        "trig",
        "rational_int",
        "log_int",
    ),
    "solvers": (
        "linear_set",
        "linear_list",
        "quadratic",
        "rational_eq",
        "exp_eq",
        "log_eq",
    ),
    "limits": ("decay", "power_limit", "exp_jet"),
    "sums/products": ("geometric", "telescoping", "product"),
}
REAL = {"decay", "power_limit", "exp_eq", "log_eq", "quadratic"}
TWO = {
    "exp_finite",
    "trig",
    "rational_int",
    "log_int",
    "linear_set",
    "linear_list",
    "rational_eq",
    "exp_jet",
    "telescoping",
}


def generate(seed=SEED):
    rng = random.Random(seed)
    for family, models in MODELS.items():
        for model in models:
            designs = [(h, d) for h in range(1, 6) for d in (-2, -1, 0, 1, 2)]
            for h, d in rng.sample(designs, 20):
                yield {"family": family, "model": model, "h": h, "d": d}


def construct(m, case, point=None):
    model, h, d = case["model"], case["h"], case["d"]
    a = m.Symbol("a", real=True) if model in REAL else m.Symbol("a")
    b = m.Symbol("b")
    x = (
        m.Symbol("x", real=True)
        if model in {"exp_eq", "log_eq", "quadratic"}
        else m.Symbol("x")
    )
    k = m.Symbol("k", integer=True, positive=True)
    p, q = (a + d, b) if point is None else point
    if model == "exp_finite":
        return (a, b), m.Integral(q * m.exp(p * x), (x, 0, h))
    if model == "exp_infinite":
        return (a, b), m.Integral(h * m.exp(-p * x), (x, 0, m.oo))
    if model == "power":
        return (a, b), m.Integral(x**p, (x, 0, h))
    if model == "trig":
        return (a, b), m.Integral(q * m.cos(p * x), (x, 0, h))
    if model == "rational_int":
        return (a, b), m.Integral(q / (1 + p * x) ** 2, (x, 0, h))
    if model == "log_int":
        return (a, b), m.Integral(q * x**p * m.log(x), (x, 0, h))
    if model == "linear_set" or model == "linear_list":
        return (a, b), (p * x - h * q, x, m.S.Complexes)
    if model == "quadratic":
        return (a, b), (x**2 - h * p, x, m.S.Reals)
    if model == "rational_eq":
        return (a, b), ((x - h * p) / (x - q), x, m.S.Complexes)
    if model == "exp_eq":
        return (a, b), (m.exp(h * x) - p, x, m.S.Reals)
    if model == "log_eq":
        return (a, b), (h * m.log(x) - p, x, m.S.Reals)
    if model == "decay":
        return (a, b), m.Limit(m.exp(-h * p * x), x, m.oo)
    if model == "power_limit":
        return (a, b), m.Limit(x ** (h * p), x, 0, dir="+")
    if model == "exp_jet":
        return (a, b), m.Limit((m.exp(p * x) - m.exp(h * q * x)) / x, x, 0)
    if model == "geometric":
        return (a, b), m.Sum(p**k, (k, h, m.oo))
    if model == "telescoping":
        return (a, b), m.Sum(q / (k * (k + h * p)), (k, 1, m.oo))
    if model == "product":
        return (a, b), m.Product(p, (k, h, m.oo))
    raise ValueError(model)


def fibers(m, case):
    h, model = case["h"], case["model"]
    r = m.Rational
    ps = [0, -2, -1, r(-1, 2), r(1, 2), 1, 2, -r(1, h), -r(2, h)]
    if model not in REAL:
        ps += [m.I, -m.I, -1 + m.I / 2, -2 - m.I, 1 + m.I, r(1, 2) + m.I / 2]
    ps = list(dict.fromkeys(map(m.sympify, ps)))
    for p in ps:
        yield p, m.S.One
        if model in TWO:
            yield p, m.S.Zero
            yield p, r(-3, 2) + m.I / 2
            if model == "rational_eq":
                yield p, h * p


def oracle(m, case, p, q):
    """(exact value, regular region); None means no finite, signed or set answer."""
    model, h = case["model"], m.Integer(case["h"])
    re, im = m.re(p), m.im(p)
    if model == "exp_finite":
        return (q * (m.exp(h * p) - 1) / p if p != 0 else h * q), p != 0
    if model == "exp_infinite":
        return (h / p, True) if re > 0 else (m.oo if im == 0 else None, False)
    if model in {"power", "log_int"}:
        if model == "log_int" and q == 0:
            return m.S.Zero, False
        t = p + 1
        if re > -1:
            value = h**t / t
            if model == "log_int":
                value *= q * (m.log(h) - 1 / t)
            return value, True
        if im == 0:
            if model == "power":
                return m.oo, False
            if m.im(q) == 0:
                return -m.sign(q) * m.oo, False
        return None, False
    if model == "trig":
        return (q * m.sin(h * p) / p if p != 0 else h * q), p != 0
    if model == "rational_int":
        if q == 0:
            return m.S.Zero, False
        if im == 0 and p <= -1 / h:
            return (m.sign(q) * m.oo if m.im(q) == 0 else None), False
        return h * q / (1 + h * p), True
    if model in {"linear_set", "linear_list"}:
        if p == 0:
            if q == 0:
                return m.S.Complexes, False
            return ([] if model == "linear_list" else m.S.EmptySet), False
        return ([h * q / p] if model == "linear_list" else m.FiniteSet(h * q / p)), True
    if model == "quadratic":
        return (
            m.FiniteSet(-m.sqrt(h * p), m.sqrt(h * p)) if p >= 0 else m.S.EmptySet
        ), p > 0
    if model == "rational_eq":
        return (m.FiniteSet(h * p), True) if h * p != q else (m.S.EmptySet, False)
    if model == "exp_eq":
        return (m.FiniteSet(m.log(p) / h), True) if p > 0 else (m.S.EmptySet, False)
    if model == "log_eq":
        return m.FiniteSet(m.exp(p / h)), True
    if model == "decay" or model == "power_limit":
        return (m.S.Zero if p > 0 else m.S.One if p == 0 else m.oo), p > 0
    if model == "exp_jet":
        return p - h * q, True
    if model == "geometric":
        if re * re + im * im < 1:
            return p**h / (1 - p), True
        return (m.oo if im == 0 and p >= 1 else None), False
    if model == "telescoping":
        if q == 0:
            return m.S.Zero, False
        t = h * p
        if im == 0 and t.is_integer and t < 0:
            return None, False
        # Partial fractions and the convergent defining series of digamma.
        return (
            q * m.pi**2 / 6
            if t == 0
            else q * (m.polygamma(0, 1 + t) + m.EulerGamma) / t
        ), t != 0
    if model == "product":
        if re * re + im * im < 1:
            return m.S.Zero, True
        return (m.S.One if p == 1 else m.oo if im == 0 and p > 1 else None), False
    raise ValueError(model)


def produce(m, case, problem, *, solve=None):
    model = case["model"]
    if isinstance(problem, tuple):
        f, x, domain = problem
        if model == "linear_list":
            return (m.solve if solve is None else solve)(f, x)
        return m.solveset(f, x, domain=domain)
    args = (problem.function, *problem.limits) if hasattr(problem, "limits") else ()
    return {
        "integrals": lambda: m.integrate(*args),
        "limits": lambda: m.limit(*problem.args[:3], dir=str(problem.args[3])),
        "sums/products": lambda: (m.product if model == "product" else m.summation)(
            *args
        ),
    }[case["family"]]()


def equal(m, got, want):
    if got == want:
        return True
    if isinstance(got, (list, m.FiniteSet)) and isinstance(want, type(got)):
        return len(got) == len(want) and all(
            any(equal(m, g, w) for g in got) for w in want
        )
    if isinstance(got, m.Expr) and isinstance(want, m.Expr):
        invalid = (m.nan, m.zoo, m.oo, -m.oo)
        if not got.has(*invalid) and not want.has(*invalid):
            residual = (got - want).expand()
            return residual == 0 or residual.expand(complex=True).expand() == 0
    return False


def preserved(m, got, problem):
    if isinstance(problem, tuple):
        f, x, domain = problem
        return isinstance(got, m.ConditionSet) and got == m.ConditionSet(
            x, m.Eq(f, 0), domain
        )
    return isinstance(got, type(problem)) and (
        got == problem
        or (
            isinstance(got, m.Integral)
            and got.limits == problem.limits
            and (got.function - problem.function).expand() == 0
        )
    )


def specialize(got, replacements):
    if isinstance(got, list):
        return [specialize(g, replacements) for g in got]
    for key, value in replacements:
        got = got.subs(key, value)
    return got


def compare(m, case, params, problem, result):
    failures, holds = [], []
    global_hold = preserved(m, result, problem)
    coefficient = params[0] + case["d"]
    guarded_list = case["model"] == "linear_list" and result == [
        m.Piecewise((case["h"] * params[1] / coefficient, m.Ne(coefficient, 0)))
    ]
    for p, q in fibers(m, case):
        point = [str(p), str(q)]
        want, regular = oracle(m, case, p, q)
        if global_hold:
            holds.append(point)
            continue
        info = {"point": point, "expected": str(want), "regular": bool(regular)}
        try:
            got = specialize(result, ((params[0], p - case["d"]), (params[1], q)))
            _, fiber_problem = construct(m, case, (p, q))
            if preserved(m, got, fiber_problem):
                if want is not None:
                    holds.append(point)
                continue
            if guarded_list and p == 0 and got == [m.nan]:
                # This carrier does not claim a solution on the degenerate
                # fiber. All regular fibers still run against the exact oracle.
                holds.append(point)
                continue
            if want is not None and equal(m, got, want):
                continue
            info["got"] = str(got)
        except Exception as exc:  # noqa: BLE001 - specialization failures, not safe declines
            info["got"] = f"{type(exc).__name__}: {exc}"
        failures.append(info)
    status = (
        (
            "refuted"
            if any(f["regular"] for f in failures) or holds
            else "correct-generic-only"
        )
        if failures
        else ("declined" if holds else "correct-with-conditions")
    )
    return {
        "status": status,
        "failures": failures,
        "holds": holds,
        "value": str(result),
    }


def adapt(backend):
    if backend != "reference" and (path := os.environ.get("BELA_AUDIT19_EXTENSION")):
        key = "sympy_bela._sympy_bela"
        spec = importlib.util.spec_from_file_location(key, path)
        if spec is None or spec.loader is None or key in sys.modules:
            raise RuntimeError(f"cannot install isolated native baseline {path}")
        native = importlib.util.module_from_spec(spec)
        sys.modules[key] = native
        spec.loader.exec_module(native)
    m, activate = producer_backend(backend)

    def run(case):
        with activate():
            params, problem = construct(m, case)
            try:
                result = produce(
                    m,
                    case,
                    problem,
                    solve=native_solve if backend == "native" else None,
                )
            except NotImplementedError as exc:
                message = str(exc)
                # A known symbolic limitation, not a failed evaluation or a panic.
                safe = (
                    case["model"] in {"decay", "power_limit"}
                    and (
                        "depends on the sign" in message
                        or message.startswith("Not sure of sign of ")
                    )
                ) or (
                    case["model"] == "linear_list" and "conditional affine" in message
                )
                return {
                    "status": "declined" if safe else "producer-error",
                    "detail": message,
                }
            except Exception as exc:  # noqa: BLE001 - ledger records unexpected producer errors
                return {
                    "status": "producer-error",
                    "detail": f"{type(exc).__name__}: {exc}",
                }
            return compare(m, case, params, problem, result)

    return run, lambda: None


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("output", type=Path)
    ap.add_argument("--seed", type=int, default=SEED)
    ap.add_argument(
        "--backend", action="append", choices=("native", "dialect", "reference")
    )
    ap.add_argument("--model", action="append", choices=sum(MODELS.values(), ()))
    ap.add_argument("--per-model", type=int, default=20)
    ap.add_argument("--extension", type=Path, help="isolated native baseline binary")
    args = ap.parse_args()
    totals, selected = Counter(), Counter()
    with args.output.open("w", encoding="utf-8") as f:
        for backend in args.backend or ("native", "dialect", "reference"):
            worker = None
            try:
                for case in generate(args.seed):
                    model = case["model"]
                    if args.model and model not in args.model:
                        continue
                    if selected[backend, model] >= args.per_model:
                        continue
                    selected[backend, model] += 1
                    if worker is None:
                        worker = Worker(
                            "audit19",
                            backend,
                            30,
                            audit_extension=args.extension.resolve(strict=True)
                            if args.extension
                            else None,
                        )
                    try:
                        got = worker.replay({"case": case}, monotonic() + 12)
                    except (EOFError, queue.Empty, BrokenPipeError) as exc:
                        got = {"status": "worker-error", "detail": type(exc).__name__}
                        worker.close()
                        worker = None
                    totals[backend, case["family"], got["status"]] += 1
                    f.write(dumps(dict(backend=backend, case=case, **got)) + "\n")
                    f.flush()
            finally:
                if worker is not None:
                    worker.close()
    for key, count in sorted(totals.items()):
        print(*key, count)


if __name__ == "__main__":
    main()
