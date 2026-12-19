# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""Parametric fibers: exact antiderivatives, root sets, limits and sums."""

import argparse
import queue
import sys
from collections import Counter
from pathlib import Path
from time import monotonic

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from just.fuzzing.hunt15_hunt.run import native_solve, producer_backend
from just.fuzzing.hunt_guard.import_rows import dumps
from just.fuzzing.hunt_guard.replay import Worker

MODELS = (
    "laplace",
    "moment",
    "finiteexp",
    "affine",
    "homogeneous",
    "quadratic",
    "solve",
    "limitexp",
    "limitcancel",
    "sumgeom",
    "sumtel",
)


def generate():
    for model in MODELS:
        for offset in (0, 1, -2):
            yield {"model": model, "offset": offset}


def construct(m, case, *, solve=None):
    solve = m.solve if solve is None else solve
    model = case["model"]
    a = (
        m.Symbol("a", real=True)
        if model in {"quadratic", "limitexp"}
        else m.Symbol("a")
    )
    x = m.Symbol("x")
    k = m.Symbol("k", integer=True)
    b = a + case["offset"]
    call = {
        "laplace": lambda: m.integrate(m.exp(-b * x), (x, 0, m.oo)),
        "moment": lambda: m.integrate(x**b, (x, 0, 1)),
        "finiteexp": lambda: m.integrate(m.exp(b * x), (x, 0, 1)),
        "affine": lambda: m.solveset(b * x - 1, x),
        "homogeneous": lambda: m.solveset(b * x, x),
        "quadratic": lambda: m.solveset(x * x - b, x, domain=m.S.Reals),
        "solve": lambda: solve(b * x - 1, x),
        "limitexp": lambda: m.limit(m.exp(-b * x), x, m.oo),
        "limitcancel": lambda: m.limit((m.exp(b * x) - 1) / x, x, 0),
        "sumgeom": lambda: m.summation(b**k, (k, 0, m.oo)),
        "sumtel": lambda: m.summation(b / (k * (k + 1)), (k, 1, m.oo)),
    }[model]
    return a, call


def fibers(m, model):
    q = m.Rational
    values = [
        (-3, 0),
        (-2, 0),
        (-1, 0),
        (q(-1, 2), 0),
        (0, 0),
        (q(1, 2), 0),
        (1, 0),
        (q(3, 2), 0),
        (2, 0),
        (4, 0),
    ]
    if model not in {"quadratic", "limitexp"}:
        values += [
            (i, j) for i in (-2, -1, q(-1, 2), 0, q(1, 2), 1, 2) for j in (q(-1, 2), 1)
        ]
    for r, i in values:
        yield m.sympify(r), m.sympify(i), r + i * m.I


def expected(m, model, r, i, b):
    """Return (value or None for nonconvergence, regular fiber).

    Formulas use endpoint antiderivatives, polynomial root enumeration,
    leading-term Taylor coefficients and geometric/telescoping partial sums.
    No producer operations under audit are called here.
    """
    if model == "laplace":
        return (1 / b, True) if r > 0 else (m.oo if i == 0 else None, False)
    if model == "moment":
        return (1 / (b + 1), True) if r > -1 else (m.oo if i == 0 else None, False)
    if model == "finiteexp":
        return ((m.exp(b) - 1) / b, True) if b != 0 else (m.S.One, False)
    if model in {"affine", "solve"}:
        if model == "solve":
            return ([1 / b], True) if b != 0 else ([], False)
        return (m.FiniteSet(1 / b), True) if b != 0 else (m.S.EmptySet, False)
    if model == "homogeneous":
        return (m.FiniteSet(0), True) if b != 0 else (m.S.Complexes, False)
    if model == "quadratic":
        return (m.FiniteSet(-m.sqrt(b), m.sqrt(b)) if r >= 0 else m.S.EmptySet, r > 0)
    if model == "limitexp":
        return (m.S.Zero if r > 0 else m.S.One if r == 0 else m.oo, r > 0)
    if model == "limitcancel":
        return b, b != 0
    if model == "sumgeom":
        return (
            (1 / (1 - b), True)
            if r * r + i * i < 1
            else (m.oo if r >= 1 and i == 0 else None, False)
        )
    if model == "sumtel":
        return b, b != 0
    raise ValueError(model)


def held(m, x):
    return isinstance(x, (m.Integral, m.Sum, m.Limit, m.ConditionSet))


def specialize(m, x, a, value):
    if isinstance(x, list):
        return [specialize(m, t, a, value) for t in x]
    return x.subs(a, value)


def valid_hold(m, model, b, got):
    x = m.Symbol("x")
    k = m.Symbol("k", integer=True)
    if model == "laplace":
        return (
            isinstance(got, m.Integral)
            and got.limits == ((x, 0, m.oo),)
            and got.function.func == m.exp
            and (got.function.args[0] + b * x).expand() == 0
        )
    if model == "moment":
        return got == m.Integral(x**b, (x, 0, 1))
    if model == "sumgeom":
        return got == m.Sum(b**k, (k, 0, m.oo))
    if model in {"affine", "homogeneous"}:
        return got == m.ConditionSet(
            x, m.Eq(b * x - int(model == "affine"), 0), m.S.Complexes
        )
    return False


def compare(m, case, a, result):
    failures, declined = [], []
    generic_ok = True
    model = case["model"]
    if model in {"affine", "homogeneous"} and isinstance(result, m.ConditionSet):
        x = m.Symbol("x")
        b = a + case["offset"]
        if result == m.ConditionSet(
            x, m.Eq(b * x - int(model == "affine"), 0), m.S.Complexes
        ):
            # ConditionSet.subs does not substitute inside the predicate in
            # this dialect. Check the exact preserved predicate and bind the
            # free parameter explicitly, without invoking the solver again.
            for _, _, point in fibers(m, model):
                predicate = result.condition.xreplace({a: point - case["offset"]})
                expected_predicate = m.Eq(point * x - int(model == "affine"), 0)
                if predicate != expected_predicate:
                    return {
                        "status": "refuted",
                        "value": str(result),
                        "failures": [{"b": str(point)}],
                    }
                declined.append(str(point))
            return {
                "status": "declined",
                "failures": [],
                "declined": declined,
                "value": str(result),
            }
    coefficient = a + case["offset"]
    guarded_solve = model == "solve" and result == [
        m.Piecewise((1 / coefficient, m.Ne(coefficient, 0)))
    ]
    for r, i, point in fibers(m, model):
        want, regular = expected(m, model, r, i, point)
        try:
            got = specialize(m, result, a, point - case["offset"])
        except Exception as exc:  # noqa: BLE001 - preserve bad specialization evidence
            got = f"{type(exc).__name__}: {exc}"
        if held(m, got) and valid_hold(m, model, point, got):
            if regular or model in {
                "finiteexp",
                "affine",
                "solve",
                "homogeneous",
                "quadratic",
                "limitexp",
                "limitcancel",
                "sumtel",
            }:
                declined.append(str(point))
            continue
        if guarded_solve and point == 0 and got == [m.nan] and want == []:
            # The false guard asserts no candidate. In this model the
            # degenerate equation is exactly -1=0, so there are no roots.
            continue
        if want is not None and got == want:
            continue
        # Both values are already specialized. Normal forms may differ
        # (notably exact complex division), so compare their exact residual.
        if (
            isinstance(got, m.Expr)
            and isinstance(want, m.Expr)
            and got.is_finite
            and want.is_finite
        ) and (got - want).expand(complex=True) == 0:
            continue
        generic_ok &= not regular
        failures.append(
            {
                "b": str(point),
                "expected": str(want),
                "got": str(got),
                "regular": bool(regular),
            }
        )
    kind = (
        ("correct-generic-only" if generic_ok and not declined else "refuted")
        if failures
        else ("declined" if declined else "correct-with-conditions")
    )
    return {
        "status": kind,
        "failures": failures,
        "declined": declined,
        "value": str(result),
    }


def adapt(backend):
    m, activate = producer_backend(backend)

    def run(case):
        with activate():
            a, call = construct(
                m, case, solve=native_solve if backend == "native" else None
            )
            try:
                result = call()
            except Exception as exc:  # noqa: BLE001 - black-box result
                message = str(exc)
                safe = isinstance(exc, NotImplementedError) and (
                    (
                        case["model"] == "solve"
                        and message.startswith("conditional affine")
                    )
                    or (
                        case["model"] == "limitexp" and "depends on the sign" in message
                    )
                )
                return {
                    "status": "declined" if safe else "worker-error",
                    "exception": f"{type(exc).__name__}: {message}",
                }
            return compare(m, case, a, result)

    return run, lambda: None


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("output", type=Path)
    args = ap.parse_args()
    totals = Counter()
    with args.output.open("w", encoding="utf-8") as f:
        for backend in ("native", "dialect", "reference"):
            worker = None
            try:
                for case in generate():
                    if worker is None:
                        worker = Worker("audit18", backend, 30)
                    try:
                        got = worker.replay({"case": case}, monotonic() + 15)
                    except (EOFError, queue.Empty, BrokenPipeError) as exc:
                        got = {
                            "status": "worker-error",
                            "exception": type(exc).__name__,
                        }
                        worker.close()
                        worker = None
                    totals[backend, got["status"]] += 1
                    f.write(dumps(dict(backend=backend, case=case, **got)) + "\n")
                    f.flush()
            finally:
                if worker is not None:
                    worker.close()
    for key, count in sorted(totals.items()):
        print(*key, count)


if __name__ == "__main__":
    main()
