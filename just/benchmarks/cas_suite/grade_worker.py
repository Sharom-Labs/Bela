"""Independent verifier: SymPy (pinned 1.14) plus high-precision evalf/mpmath.

Every system's answer, bela and SymPy alike, is graded here by the same
code at the same seeded points. Run as ``python -m just.benchmarks.cas_suite.grade_worker``
in an interpreter with SymPy installed; the protocol matches batch_worker
(config line, ``ready``, then one ``result`` per request). Before the
(possibly slow) symbolic check a ``partial`` event carries the numerical
verdict, so a symbolic timeout still leaves a numerical grade.

Verdicts (verified, branch, realline, wrong, unverifiable, unevaluated) are
defined in verdicts.py.
"""

import contextlib
import json
import random
import re
import sys
import time

import mpmath
import sympy as sp
from sympy.core.function import AppliedUndef

from just.runtime.portable import deadline

from .convert import SYMPY_HELPERS
from .verdicts import POINTS, numeric_verdict
from .worker import parse_expression

PREFIX = "CAS_EVENT "
DIGITS, CONFIRM_DIGITS = 30, 50
PASS, FAIL = mpmath.mpf("1e-12"), mpmath.mpf("1e-8")
POINT_SECONDS, NUMERIC_SECONDS = 5, 30
MAX_SIMPLIFY_OPS = 400  # larger residuals rarely simplify within the cap


class Slow(Exception):
    pass


@contextlib.contextmanager
def time_limit(seconds):
    """Skip a point whose evaluation is too slow (setitimer where it exists,
    else a watchdog thread that cannot interrupt native code)."""
    with deadline(seconds, Slow):
        yield


NON_HOLOMORPHIC = (
    sp.Abs,
    sp.sign,
    sp.re,
    sp.im,
    sp.conjugate,
    sp.arg,
    sp.floor,
    sp.ceiling,
    sp.Heaviside,
    sp.DiracDelta,
    sp.Min,
    sp.Max,
)
# Abbasi's function classes: 1 elementary, 2 special, 3 hypergeometric-like.
SPECIAL = {
    "erf",
    "erfc",
    "erfi",
    "Ei",
    "Si",
    "Ci",
    "Shi",
    "Chi",
    "li",
    "Li",
    "expint",
    "gamma",
    "uppergamma",
    "lowergamma",
    "loggamma",
    "polygamma",
    "digamma",
    "beta",
    "zeta",
    "polylog",
    "LambertW",
    "elliptic_f",
    "elliptic_e",
    "elliptic_pi",
    "elliptic_k",
    "fresnels",
    "fresnelc",
    "besselj",
    "bessely",
    "besseli",
    "besselk",
    "airyai",
    "airybi",
    "dilog",
    "Gamma",
}
HYPER = {"hyper", "meijerg", "appellf1", "AppellF1", "hyp2f1", "Hypergeometric2F1"}


def emit(**event):
    sys.stdout.write(PREFIX + json.dumps(event, default=str) + "\n")
    sys.stdout.flush()


def function_class(text):
    names = set(re.findall(r"\b([A-Za-z_][A-Za-z0-9_]*)\s*\(", text or ""))
    return 3 if names & HYPER else 2 if names & SPECIAL else 1


def leaf_count(expr):
    return sum(1 for _ in sp.preorder_traversal(expr))


def parse_result(text, symbols):
    namespace = {name: sp.Symbol(name) for name in symbols}
    for name, source in SYMPY_HELPERS.items():
        namespace[name] = eval(source, vars(sp))
    namespace.setdefault("root", sp.root)
    # Engine output (not downloaded text) uses SymPy syntax; unknown names
    # become plain symbols or undefined functions, which never verify.
    return sp.sympify(text, locals=namespace)


def rational(rng, lo, hi):
    n = rng.randint(int(lo * 97), int(hi * 97))
    if n % 97 == 0:  # avoid integers such as x = 1, common singular points
        n += 1
    return sp.Rational(n, 97)


def regions(holomorphic):
    """(name, x sampler, parameter sampler) on several branch regions."""
    # Magnitudes on both sides of 1 (|x| < 1 and |x| > 1 often select
    # different Piecewise branches or branch cuts).
    real_pos = lambda r: rational(r, 0.1, 1) if r.random() < 0.5 else rational(r, 1, 4)
    real_neg = lambda r: -real_pos(r)
    upper = lambda r: rational(r, -2, 2) + sp.I * rational(r, 0.2, 2)
    lower = lambda r: rational(r, -2, 2) - sp.I * rational(r, 0.2, 2)
    out = [("x>0", real_pos, real_pos), ("x<0", real_neg, real_pos)]
    if holomorphic:
        out += [("Im x>0", upper, real_pos), ("Im x<0", lower, lower)]
    return out


def magnitude(value):
    if not value.is_number or value.has(sp.nan, sp.zoo, sp.oo, -sp.oo):
        return None
    re_, im_ = value.as_real_imag()
    try:
        return mpmath.sqrt(
            mpmath.mpf(str(sp.N(re_, 20))) ** 2 + mpmath.mpf(str(sp.N(im_, 20))) ** 2
        )
    except (TypeError, ValueError):
        return None


def point_error(residual, integrand, values, digits):
    r = residual.evalf(digits, subs=values)
    v = integrand.evalf(digits, subs=values)
    er, ev = magnitude(r), magnitude(v)
    if er is None or ev is None or ev > mpmath.mpf(10) ** 12:
        return None
    imag = magnitude(sp.im(v))
    real = imag is not None and imag <= mpmath.mpf(10) ** -20 * max(1, ev)
    return er / max(mpmath.mpf(1), ev), real


def numeric(derivative, f, x, seed):
    residual = derivative - f
    holomorphic = not (derivative.has(*NON_HOLOMORPHIC) or f.has(*NON_HOLOMORPHIC))
    params = sorted((derivative.free_symbols | f.free_symbols) - {x}, key=str)
    report = []
    budget = time.perf_counter() + NUMERIC_SECONDS
    for name, xs, ps in regions(holomorphic):
        rng = random.Random(f"{seed}:{name}")
        points = []
        # Real-only sampling (non-holomorphic answers) gets more points.
        wanted = POINTS if holomorphic else 2 * POINTS
        for _ in range(wanted * 4):
            if len(points) >= wanted:
                break
            values = {x: xs(rng), **{p: ps(rng) for p in params}}
            if time.perf_counter() > budget:
                break
            try:
                with time_limit(POINT_SECONDS):
                    found = point_error(residual, f, values, DIGITS)
                    if found is not None and found[0] > PASS:
                        found = point_error(residual, f, values, CONFIRM_DIGITS)
            except Exception:  # noqa: BLE001 -- unevaluable/slow point is skipped
                found = None
            if found is None:
                continue
            err, real_value = found
            verdict = "pass" if err <= PASS else "fail" if err >= FAIL else "unclear"
            points.append(
                {
                    "values": {str(k): str(v) for k, v in values.items()},
                    "error": mpmath.nstr(err, 6),
                    "verdict": verdict,
                    # real x, real parameters and a real integrand value: no
                    # branch choice can excuse a mismatch here.
                    "real_line": name.startswith("x") and real_value,
                }
            )
        report.append({"region": name, "points": points})
    return report


def grade(request):
    f = parse_expression(request["integrand"], sp)
    x = sp.Symbol(request["variable"])
    names = {str(s) for s in f.free_symbols} | {request["variable"]}
    F = parse_result(request["result"], names)
    out = {
        "leaf_count": leaf_count(F),
        "function_class": function_class(request["result"]),
        "has_I": bool(F.has(sp.I)),
    }
    optimal = request.get("optimal")
    try:
        opt = parse_expression(optimal, sp) if optimal else None
        out["optimal_leaf_count"] = leaf_count(opt) if opt is not None else None
    except Exception:  # noqa: BLE001 -- optional grading input
        out["optimal_leaf_count"] = None
    out["optimal_function_class"] = function_class(optimal) if optimal else None
    out["optimal_has_I"] = bool(optimal and re.search(r"\bI\b", optimal))
    if F.has(sp.Integral):
        return {**out, "verdict": "unevaluated"}
    unknown = sorted({str(u.func) for u in F.atoms(AppliedUndef)})
    if unknown:  # e.g. FriCAS weierstrassZeta: SymPy can't evaluate it
        return {**out, "verdict": "unverifiable", "unknown_functions": unknown}
    if F.has(*NON_HOLOMORPHIC) or f.has(*NON_HOLOMORPHIC):
        # Only real points are sampled; differentiate with real symbols so
        # d/dx Abs(x) is sign(x), not an unevaluable re/im Derivative.
        real = {
            v: sp.Symbol(str(v), real=True) for v in F.free_symbols | f.free_symbols
        }
        F, f, x = F.xreplace(real), f.xreplace(real), real.get(x, x)
    derivative = sp.diff(F, x)
    report = numeric(derivative, f, x, request["seed"])
    piecewise = F.has(sp.Piecewise)
    verdict, reason = numeric_verdict(report, piecewise)
    out.update(
        numeric=report,
        numeric_verdict=verdict,
        wrong_reason=reason,
        piecewise=piecewise,
    )
    emit(event="partial", id=request["id"], **out)
    symbolic = None
    # A numerical verdict is decisive; simplify (slow on big answers) is
    # only needed to settle answers the points could not.
    residual = derivative - f
    if (
        out["numeric_verdict"] == "unverifiable"
        and sp.count_ops(residual) <= MAX_SIMPLIFY_OPS
    ):
        try:
            symbolic = sp.expand(residual) == 0 or sp.simplify(residual) == 0
        except Exception as exc:  # noqa: BLE001 -- simplifier failure is not proof
            out["symbolic_error"] = f"{type(exc).__name__}: {exc}"[:300]
    out["symbolic_zero"] = (
        symbolic if out["numeric_verdict"] == "unverifiable" else "not needed"
    )
    verdict = out["numeric_verdict"]
    if symbolic and verdict == "unverifiable":
        verdict = "verified"
    return {**out, "verdict": verdict}


def main():
    sys.stdin.readline()  # config, unused
    emit(
        event="ready",
        sympy=sp.__version__,
        mpmath=mpmath.__version__,
        python=sys.version.split()[0],
    )
    for line in sys.stdin:
        request = json.loads(line)
        start = time.perf_counter()
        try:
            record = {"status": "graded", **grade(request)}
        except BaseException as exc:  # noqa: BLE001
            record = {
                "status": "grade_error",
                "verdict": "unverifiable",
                "error": f"{type(exc).__name__}: {exc}"[:1000],
            }
        record["grade_seconds"] = time.perf_counter() - start
        emit(event="result", id=request["id"], **record)


if __name__ == "__main__":
    main()
