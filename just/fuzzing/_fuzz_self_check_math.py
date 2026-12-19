"""Arb-backed properties, executed only in the existing fuzz worker.

100+ digit balls, twenty deterministic random real/complex points, respecting
symbol assumptions. A separated ball is a certificate; overlap, singularity,
unsupported syntax and exhausted budgets are never failures. Series use a
shrinking-error screen followed by a certified Cauchy coefficient: a bad ratio
alone is NOT proof of a wrong asymptotic expansion.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import hashlib
import json
import time
from dataclasses import dataclass

import sympy as S

from just.fuzzing._fuzz_self_check import ANTIDERIVATIVES, SOLVERS, VALUE_OPS
from just.referee._referee import (
    Evaluator,
    Uncertified,
    _finite,
    acb,
    arb,
    parse,
    points,
    precision,
)

BITS = 384
NPOINTS = 20


@dataclass
class Problem:
    family: str
    expr: object
    variables: tuple = ()
    args: tuple = ()
    options: dict | None = None


def problem(case):
    name = case["op"].removeprefix("@").rsplit(".", 1)[-1]
    if case["kind"] == "table":
        from just.capi.gen_capi_native_tests import sympy_arg
        from just.fuzzing._fuzz_table import decode_case

        _, args, kwargs = decode_case(case["desc"])
        args = [sympy_arg(S, a) for a in args]
        kwargs = {k: sympy_arg(S, v) for k, v in kwargs.items()}
    else:
        from just.fuzzing._fuzz_gen import build

        e, arg, x = build(case["desc"], S), case.get("arg"), S.Symbol("x")
        args, kwargs = [e], {}
        if name in (ANTIDERIVATIVES | SOLVERS) - {"roots"}:
            args += [x]
        elif name in ("N", "evalf"):
            args += [arg]
        elif name == "limit":
            args += [x, S.sympify(arg[0]), arg[1]]
        elif name in ("series", "nseries"):
            args += [x, S.sympify(arg[0]) if arg else S.S.Zero, arg[1] if arg else 3]
    if not args:
        return None
    e = args[0]
    if type(e) in (int, float):
        e = S.sympify(e)
    polynomial_gens = e.gens if isinstance(e, S.Poly) else None
    if isinstance(e, S.Poly):
        e = e.as_expr()
    if name in VALUE_OPS:
        if (
            not isinstance(e, S.Expr)
            or kwargs.get("force")
            or kwargs.get("inverse")
            or name == "nsimplify"
            and kwargs.get("tolerance") is not None
        ):
            return None
        return Problem("value", e)
    if name in ANTIDERIVATIVES:
        if name == "integrate":
            variables = args[1:] if len(args) > 1 else list(e.free_symbols)
            variables = [
                v[0] if isinstance(v, (tuple, list, S.Tuple)) and len(v) == 1 else v
                for v in variables
            ]
            if variables and all(isinstance(v, S.Symbol) for v in variables):
                if len(args) == 1 and len(variables) != 1:
                    return None
                return Problem("antiderivative", e, tuple(variables))
            if len(variables) == 1:
                v = variables[0]
                if isinstance(v, (tuple, list, S.Tuple)) and len(v) == 3:
                    return Problem("definite", e, (v[0],), tuple(v[1:]))
            return None  # mixed/multiple definite limits need a separate model
        v = args[1] if len(args) > 1 else None
        return Problem("antiderivative", e, (v,)) if isinstance(v, S.Symbol) else None
    if name in SOLVERS:
        equations = (
            list(e) if isinstance(e, (tuple, list, S.Tuple, S.FiniteSet)) else [e]
        )
        equations = [
            q.lhs - q.rhs if isinstance(q, S.Equality) else S.sympify(q)
            for q in equations
        ]
        v = (
            args[1]
            if len(args) > 1
            else polynomial_gens
            or sorted(set().union(*(q.free_symbols for q in equations)), key=str)
        )
        vs = (v,) if isinstance(v, S.Symbol) else tuple(v)
        if (
            not vs
            or not all(isinstance(s, S.Symbol) for s in vs)
            or name == "roots"
            and len(vs) != 1
        ):
            return None
        return Problem("roots" if name == "roots" else "solutions", equations, vs)
    if name in ("N", "evalf"):
        if kwargs.get("chop"):
            return None  # deliberately discards small digits
        return Problem(
            "numeric", e, args=(args[1] if len(args) > 1 else kwargs.get("n", 15),)
        )
    if name in ("limit", "series", "nseries"):
        v = args[1] if len(args) > 1 else kwargs.get("x")
        if v is None and len(e.free_symbols) == 1:
            v = next(iter(e.free_symbols))
        if not isinstance(v, S.Symbol):
            return None
        p = (
            args[2]
            if len(args) > 2
            else kwargs.get("z0" if name == "limit" else "x0", S.S.Zero)
        )
        if name == "limit":
            d = args[3] if len(args) > 3 else kwargs.get("dir", "+")
            return Problem("limit", e, (v,), (S.sympify(p), d))
        n = args[3] if len(args) > 3 else kwargs.get("n", 6)
        return Problem("series", e, (v,), (S.sympify(p), int(n)))
    return None


def result(status, reason, **extra):
    return {"status": status, "reason": reason, **extra}


def _symbols(*exprs):
    return set().union(*(getattr(e, "free_symbols", set()) for e in exprs))


def _point(p):
    return {str(s): {"real": str(v.re), "imag": str(v.im)} for s, v in p.items()}


class Checker:
    def __init__(self, deadline, seed):
        self.deadline, self.seed = deadline, seed

    def guard(self):
        if time.monotonic() >= self.deadline:
            raise Uncertified("self-check budget exhausted")

    def value(self, answer, truth, *, syms=None, family="value"):
        syms = _symbols(answer, truth) if syms is None else syms
        checked = 0
        for p in points(syms, NPOINTS, self.seed, real_first=10):
            self.guard()
            try:
                ev = Evaluator({s: v.ball() for s, v in p.items()})
                a = _finite(answer(ev) if callable(answer) else ev(answer))
                b = _finite(truth(ev) if callable(truth) else ev(truth))
                d = _finite(a - b)
                if not d.contains(0):
                    return result(
                        "wrong",
                        "Arb difference excludes zero",
                        witness={
                            "point": _point(p),
                            "difference_ball": d.str(110),
                            "precision_bits": BITS,
                            "property": family,
                        },
                        checked=checked + 1,
                    )
                scale = arb(1).max(a.abs_upper()).max(b.abs_upper())
                if d.abs_upper() <= arb(10) ** -80 * scale:
                    checked += 1
            except Uncertified:
                continue
        return result(
            "passed" if checked else "unknown",
            "sampled balls overlap zero" if checked else "no certified point",
            checked=checked,
        )

    def solutions(self, prob, answer):
        equations, vs = prob.expr, prob.variables
        if prob.family == "roots":
            if not isinstance(answer, dict):
                return result("unknown", "not a root dictionary")
            sols = [(r,) for r in answer]
        elif isinstance(answer, dict):
            sols = [answer]
        elif isinstance(answer, (list, tuple, S.FiniteSet, set)):
            sols = list(answer)
        else:
            return result("unknown", "non-enumerable solution set")
        checked = 0
        for sol in sols:
            self.guard()
            if isinstance(sol, dict):
                binds = sol
            elif len(vs) == 1 and not isinstance(sol, (tuple, list, S.Tuple)):
                binds = {vs[0]: sol}
            else:
                vals = tuple(sol)
                if len(vals) != len(vs):
                    continue
                binds = dict(zip(vs, vals))
            if any(not isinstance(v, S.Expr) or v.has(S.Float) for v in binds.values()):
                # Set-valued nonlinsolve coordinates (including EmptySet) are
                # constraints, not scalar assignments. Approximate roots also
                # do not claim an exact zero.
                continue
            es = list(equations)
            if prob.family == "roots":
                multiplicity = int(answer[sol[0]])
                if not 1 <= multiplicity <= 20:
                    continue
                es += [S.diff(equations[0], vs[0], k) for k in range(1, multiplicity)]
            for eq in es:
                residual = eq.subs(binds, simultaneous=True)
                side = self.value(residual, S.S.Zero, family="solution substitution")
                if side["status"] == "wrong":
                    side["witness"]["solution"] = {
                        str(k): S.srepr(v) for k, v in binds.items()
                    }
                    return side
                checked += side.get("checked", 0)
        return result(
            "passed" if checked else "unknown",
            "solution substitutions checked"
            if checked
            else "no enumerable exact solution",
            checked=checked,
        )

    def numeric(self, prob, answer):
        digits = int(prob.args[0])
        if not 1 <= digits <= 1000 or _symbols(prob.expr, answer):
            return result("unknown", "symbolic or out-of-budget precision")
        with precision(max(BITS, 4 * digits + 32)):
            ev = Evaluator({})
            truth, value = _finite(ev(prob.expr)), _finite(ev(answer))
            magnitude = truth.abs_upper().max(value.abs_upper())

            # Decimal last-place rounding cell, not an exact binary Float
            # compared against an arbitrarily narrower ball for pi/sqrt(2).
            def cell(t, v):
                if t.contains(0):
                    # A fixed absolute epsilon accepts false tiny nonzero
                    # answers for zero. Scale by the whole complex value:
                    # a zero component may legitimately retain roundoff at
                    # the other component's requested precision.
                    radius = 5 * magnitude * arb(10) ** -digits
                else:
                    exponent = (
                        (t.abs_upper().log() / arb(10).log()).floor().unique_fmpz()
                    )
                    # Exact powers of ten can straddle an integer log. The
                    # relative bound encloses every possible decimal cell;
                    # an undecided decade is not reason to accept false zero.
                    radius = (
                        5 * t.abs_upper() * arb(10) ** -digits
                        if exponent is None
                        else arb(10) ** (int(exponent) + 1 - digits) / 2
                    )
                return arb(v.mid(), v.rad() + radius)

            claim = acb(cell(truth.real, value.real), cell(truth.imag, value.imag))
            if not claim.overlaps(truth):
                return result(
                    "wrong",
                    "claimed digits exclude the Arb ball",
                    witness={
                        "point": {},
                        "truth_ball": truth.str(digits + 5),
                        "rounding_cell": claim.str(digits + 5),
                        "precision_bits": max(BITS, 4 * digits + 32),
                    },
                )
            return result(
                "passed" if claim.contains(truth) else "unknown",
                "digits compared to Arb rounding cell",
                checked=1,
            )

    def limit(self, prob, answer):
        x, (center, direction) = prob.variables[0], prob.args
        if answer.has(S.oo, -S.oo, S.zoo, S.nan):
            return result("unknown", "non-finite limit")
        expression, approach = prob.expr, None
        if center in (S.oo, -S.oo):
            self.guard()
            coordinate = S.Dummy("self_check_reciprocal", positive=True)
            sign = S.S.One if center == S.oo else -S.S.One
            expression = expression.subs(x, sign / coordinate)
            # Remove rational removable singularities before evaluating the
            # CLOSED t-neighbourhood. Shrinking shells excluding t=0 cannot
            # prove a wrong limit: even t itself separates from zero there.
            if expression.is_rational_function(coordinate):
                expression = S.cancel(expression)
            self.guard()
            approach = {
                "variable": S.srepr(x),
                "center": S.srepr(center),
                "substitution": f"{x} = {sign}/t",
                "coordinate": "positive t -> 0",
            }
            x, center, direction = coordinate, S.S.Zero, "+"
        elif center.has(S.oo, -S.oo):
            return result("unknown", "unsupported non-finite approach")
        checked = 0
        for p in points(
            _symbols(expression, center, answer) - {x},
            NPOINTS,
            self.seed,
            real_first=10,
        ):
            for k in (16, 40, 80, 120):
                self.guard()
                ev = Evaluator({s: v.ball() for s, v in p.items()})
                try:
                    a, v, h = ev(center), ev(answer), arb(2) ** -k
                    offset = arb(h / 2, h / 2)
                    if direction == "-":
                        offset = -offset
                    elif direction == "+-":
                        offset = arb(0, h)
                    z = a + acb(offset)
                    enclosure = _finite(Evaluator({**ev.env, x: z})(expression))
                    d = _finite(enclosure - v)
                    if not d.contains(0):
                        return result(
                            "wrong",
                            "limit excluded by neighbourhood enclosure",
                            witness={
                                "point": _point(p),
                                "h": f"2^-{k}",
                                "difference_ball": d.str(110),
                                "precision_bits": BITS,
                                **({"approach": approach} if approach else {}),
                            },
                        )
                    if d.abs_upper() <= arb(10) ** -30 * arb(1).max(v.abs_upper()):
                        checked += 1
                except Uncertified:
                    continue
        return result(
            "passed" if checked else "unknown",
            "finite neighbourhood enclosures",
            checked=checked,
        )

    def series(self, prob, answer):
        x, (center, requested) = prob.variables[0], prob.args
        if not isinstance(answer, S.Expr):
            return result("unknown", "not an expression series")
        order = answer.getO()
        # A series is LOCAL, even if SymPy omits O for a polynomial branch:
        # log(exp(x)) has local series x, not a global complex identity.
        n = requested if order is None else min(requested, int(order.getn()))
        if not 1 <= n <= 8 or center.free_symbols:
            return result("unknown", "non-analytic or out-of-budget series order")
        residual = prob.expr - answer.removeO()
        checked = 0
        for p in points(_symbols(residual) - {x}, 3, self.seed):
            self.guard()
            ev = Evaluator({s: v.ball() for s, v in p.items()})
            a, r = ev(center), arb(1) / 8
            try:
                # Certify analyticity on the whole disc BEFORE Cauchy.
                disc = acb(arb(a.real.mid(), r), arb(a.imag.mid(), r))
                _finite(Evaluator({**ev.env, x: disc}, analytic=True)(residual))
                e1 = _finite(Evaluator({**ev.env, x: a + r / 4})(residual))
                e2 = _finite(Evaluator({**ev.env, x: a + r / 8})(residual))
                at_center = _finite(Evaluator({**ev.env, x: a})(residual))
                suspect = not at_center.contains(
                    0
                ) or e2.abs_lower() > e1.abs_upper() * 3 / (2 ** (n + 1))
                if not suspect:
                    checked += 1
                    continue
                for degree in range(n):
                    self.guard()

                    def integrand(t, analytic, degree=degree, ev=ev, a=a, r=r):
                        try:
                            w = r * (acb(0, 1) * t).exp()
                            f = Evaluator({**ev.env, x: a + w}, analytic)(residual)
                            return f / w**degree
                        except Uncertified:
                            return acb("nan")

                    coefficient = _finite(
                        acb.integral(integrand, acb(0), acb(2 * arb.pi()))
                        / (2 * arb.pi())
                    )
                    if not coefficient.contains(0):
                        return result(
                            "wrong",
                            "nonzero coefficient below claimed truncation order",
                            witness={
                                "point": _point(p),
                                "degree": degree,
                                "expected_order": n,
                                "coefficient_ball": coefficient.str(110),
                                "circle": {"center": S.srepr(center), "radius": "1/8"},
                                "errors": [e1.str(20), e2.str(20)],
                                "precision_bits": BITS,
                            },
                        )
            except Uncertified:
                continue
        return result(
            "passed" if checked else "unknown",
            "truncation error shrinks at the expected order or is undecided",
            checked=checked,
        )

    def side(self, prob, answer):
        self.guard()
        inputs = prob.expr if isinstance(prob.expr, list) else [prob.expr]
        if prob.family != "numeric" and any(e.has(S.Float) for e in inputs):
            return result("unknown", "rounded inputs do not claim an exact identity")
        if any(getattr(e, "has", lambda *_: False)(S.Integral) for e in [answer]):
            return result("unknown", "unevaluated integral answer")
        if prob.family == "value":
            if answer.has(S.Float):
                return result("unknown", "inexact rewrite answer")
            return self.value(answer, prob.expr)
        if prob.family == "antiderivative":
            return self.value(
                S.diff(answer, *prob.variables), prob.expr, family="antiderivative"
            )
        if prob.family == "definite":
            integral = S.Integral(prob.expr, (prob.variables[0], *prob.args))
            return self.value(answer, integral, family="definite integral")
        if prob.family in ("solutions", "roots"):
            return self.solutions(prob, answer)
        if prob.family == "numeric":
            return self.numeric(prob, answer)
        if prob.family == "limit":
            return self.limit(prob, answer)
        return self.series(prob, answer)


def check(case, outputs, *, budget=1.0):
    deadline = time.monotonic() + budget
    # Replay/minimization remove campaign metadata; preserve witness sampling.
    core_case = {k: case[k] for k in ("desc", "kind", "op", "arg")}
    seed = hashlib.sha256(json.dumps(core_case, sort_keys=True).encode()).hexdigest()
    checker = Checker(deadline, seed)
    try:
        prob = problem(case)
    except Exception as exc:  # noqa: BLE001 - unsupported input is not a finding
        return {"status": "unknown", "reason": f"input: {type(exc).__name__}"}
    if prob is None:
        return {"status": "not-applicable"}
    out = {"family": prob.family, "precision_bits": BITS}
    with precision(BITS):
        for side in ("sympy_bela", "sympy"):
            if side == "sympy" and outputs.get("sympy") == outputs.get("sympy_bela"):
                out[side] = out["sympy_bela"]
                continue
            raw = outputs.get(side)
            if (
                side == "sympy"
                and raw
                and raw[0] == "known"
                and case["kind"] == "table"
            ):
                # Differential allowlists must not hide the actual mathematical
                # answer. Re-evaluate this rare reference inside the SAME
                # budget/worker, and retain the reviewed-bug evidence.
                from just.capi.gen_capi_native_tests import call
                from just.fuzzing._fuzz_table import decode_case
                from just.fuzzing._fuzz_table_run import _render

                out["reviewed_sympy_bug"] = raw[1]
                try:
                    op, args, kwargs = decode_case(case["desc"])
                    raw = [
                        "ok",
                        call(
                            S,
                            op,
                            args,
                            kwargs,
                            render=lambda value: _render(value, S),
                            raise_errors=True,
                        ),
                    ]
                except Exception as exc:  # noqa: BLE001
                    raw = ["err", type(exc).__name__]
            if not raw or raw[0] != "ok":
                out[side] = result("unknown", "no successful answer")
                continue
            try:
                answer = parse(raw[1])
                out[side] = checker.side(prob, answer)
            except Exception as exc:  # noqa: BLE001 - unsupported answers are not proofs
                out[side] = result("unknown", str(exc)[:200])
    return out
