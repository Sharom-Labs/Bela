"""Adapt raw producer results to native proof obligations; never rerun a producer."""

from just.fuzzing import _fuzz_interval_proofs as intervals
from just.fuzzing import _fuzz_recovery as fallback
from just.fuzzing._fuzz_extended_checks import EXTENDED
from just.fuzzing._fuzz_more_checks import OPS as MORE

ORIGINAL = frozenset({"factor", "integrate", "solve", "dsolve", "simplify"})


OPS = ORIGINAL | EXTENDED | MORE


def operation(op):
    name = op.removeprefix("@")
    if name in EXTENDED:
        return name
    if name.startswith("Expr.") and name[5:] in ("series", "limit"):
        return name[5:]
    return name.rsplit(".", 1)[-1] if name.rsplit(".", 1)[-1] in ORIGINAL else name


def supports(case):
    return operation(case["op"]) in OPS


def unknown(reason, stage="checker"):
    return {"kind": "unknown", "reason": reason, "stage": stage}


def residual(m, equation):
    if isinstance(equation, m.Equality):
        return m.Add(equation.lhs, -equation.rhs, evaluate=False)
    return equation


def ode(m, check, equation, candidate, function, ics):
    from sympy_bela.sympy.core.function import AppliedUndef

    if not isinstance(candidate, m.Equality):
        return unknown("not an explicit ODE equation")
    if function is None:
        function = candidate.lhs
    if not isinstance(function, AppliedUndef) or len(function.args) != 1:
        return unknown("not one scalar dependent function")
    x = function.args[0]
    if not isinstance(x, m.Symbol) or candidate.lhs != function:
        return unknown("not an explicit scalar ODE solution")
    eq = residual(m, equation)
    if not isinstance(eq, m.Expr) or eq.atoms(AppliedUndef) != {function}:
        return unknown("unsupported ODE equation")
    derivatives = eq.atoms(m.Derivative)
    if not derivatives or any(
        d.expr != function or any(v != x for v in d.variables) for d in derivatives
    ):
        return unknown("unsupported ODE derivatives")
    n = max(len(d.variables) for d in derivatives)
    if n > 6:
        return unknown("ODE order budget")
    initial = []
    if not isinstance(ics, dict) or len(ics) > 16:
        return unknown("unsupported ODE initial conditions")
    for k, v in ics.items():
        if isinstance(k, AppliedUndef) and k.func == function.func and len(k.args) == 1:
            initial.append((0, k.args[0], v))
        elif (
            isinstance(k, m.Subs)
            and k.variables == (x,)
            and len(k.point) == 1
            and isinstance(k.expr, m.Derivative)
            and k.expr.expr == function
            and all(w == x for w in k.expr.variables)
        ):
            initial.append((len(k.expr.variables), k.point[0], v))
        else:
            return unknown("unsupported ODE initial condition")
    jet = [m.Dummy(f"_jet{i}") for i in range(n + 1)]
    rules = {function: jet[0], **{d: jet[len(d.variables)] for d in derivatives}}
    if (
        n == 1
        and not initial
        and (candidate.rhs.has(m.Piecewise) or eq.has(m.Piecewise))
    ):
        marker = jet[1]
        remainder = eq.xreplace({m.Derivative(function, x): marker}) - marker
        if not remainder.has(
            marker, AppliedUndef, m.Derivative
        ) and fallback.ode_family(m, eq, function, x, candidate.rhs, []):
            rhs = candidate.rhs.xreplace(
                dict.fromkeys(
                    candidate.rhs.free_symbols - eq.free_symbols - {x}, m.S.Zero
                )
            )
            row = intervals.laurent_forcing_primitive(
                m, -remainder, x, rhs
            ) or intervals.primitive(m, -remainder, x, rhs)
            if row is not None:
                return row
    row = fallback.require_exact(
        check(eq.xreplace(rules), x, jet, candidate.rhs, initial)
    )
    if row["kind"] == "proven-by-exact-check" and not fallback.ode_family(
        m, eq, function, x, candidate.rhs, initial
    ):
        return unknown("general solution or uniqueness not established")
    return row


def verdicts(m, op, args, kw, result, *, recover=True):
    from just.fuzzing import _checker_ops as v

    family = operation(op)
    if not args:
        return [unknown("no positional input")]
    inp, *rest = args
    deferred = tuple(
        cls
        for name in ("Integral", "Limit", "Sum", "Product", "ConditionSet")
        if (cls := getattr(m, name, None)) is not None
    )
    if isinstance(result, m.Basic) and result.has(*deferred):
        if recover and family == "dsolve" and len(rest) <= 1:
            row = fallback.held_ode(
                m, inp, rest[0] if rest else kw.get("func"), result, kw
            )
            if row is not None:
                row = fallback.require_exact(row)
                function = rest[0] if rest else kw.get("func")
                if row["kind"] == "proven-by-exact-check" and not fallback.ode_family(
                    m, residual(m, inp), function, function.args[0], result.rhs, []
                ):
                    return [
                        unknown("held primitive did not establish a general solution")
                    ]
                return [{**row, "recovery": "held continuous primitive"}]
        return [unknown("producer returned deferred expression", "producer-deferred")]
    if family in MORE:
        from just.fuzzing._fuzz_more_checks import check as more_check

        return [more_check(m, family, inp, rest, kw, result)]
    if family in EXTENDED - {"rubi_integrate"}:
        from just.fuzzing._fuzz_extended_checks import check as extended_check

        return [extended_check(m, family, inp, rest, kw, result)]
    if family in {"factor", "simplify"}:
        if family == "factor" and kw.get("modulus") is not None:
            return [unknown("modular factorization")]
        if isinstance(inp, m.Poly) and isinstance(result, m.Poly):
            if getattr(inp.domain, "is_FiniteField", False):
                return [unknown("finite field factorization")]
            inp, result = inp.as_expr(), result.as_expr()
        if isinstance(inp, m.Expr) and isinstance(result, m.Expr):
            row = getattr(v, f"check_{family}")(inp, result)
            # This obligation is value preservation (including shared domain),
            # not proof that the expression was evaluated or irreducible.
            if recover and row["kind"] == "unknown" and inp == result:
                return [
                    {
                        "kind": "proven-by-exact-check",
                        "recovery": row["reason"],
                        "method": "structural-preservation",
                    }
                ]
            return [row]
    if (
        family in {"integrate", "rubi_integrate"}
        and isinstance(inp, m.Expr)
        and isinstance(result, m.Expr)
    ):
        if (
            len(rest) == 1
            and isinstance(rest[0], (tuple, list, m.Tuple))
            and len(rest[0]) == 1
        ):
            rest = [rest[0][0]]
        if not rest and len(inp.free_symbols) == 1:
            rest = list(inp.free_symbols)
        if len(rest) == 1 and isinstance(rest[0], m.Symbol):
            if recover and (inp.has(m.Piecewise) or result.has(m.Piecewise)):
                exact = intervals.primitive(m, inp, rest[0], result)
                if exact is not None:
                    return [exact]
            row = v.check_antiderivative(inp, rest[0], result)
            if recover and row["kind"] == "unknown":
                normalized = fallback.imaginary_erf(m, result)
                if normalized != result:
                    refined = v.check_antiderivative(inp, rest[0], normalized)
                    if refined["kind"] != "unknown":
                        return [
                            fallback.require_exact(
                                {**refined, "recovery": row["reason"]}
                            )
                        ]
            return [fallback.require_exact(row)]
        if (
            family == "integrate"
            and len(rest) == 1
            and isinstance(rest[0], (list, tuple, m.Tuple))
            and len(rest[0]) == 3
        ):
            from just.fuzzing._fuzz_more_checks import definite

            return [definite(m, inp, rest[0], kw, result)]
        return [unknown("not one indefinite integration variable")]
    if family == "solve":
        if isinstance(inp, (list, tuple, m.Tuple)) and len(inp) == 1:
            inp = inp[0]
        eq = residual(m, inp)
        if not isinstance(eq, m.Expr):
            return [unknown("not one scalar equation")]
        if len(rest) == 1 and isinstance(rest[0], (list, tuple, m.Tuple)):
            rest = list(rest[0])
        if not rest and len(eq.free_symbols) == 1:
            rest = list(eq.free_symbols)
        if len(rest) != 1 or not isinstance(rest[0], m.Symbol):
            return [unknown("not one scalar solving variable")]
        x = rest[0]
        if recover and not kw:
            from just.fuzzing._fuzz_cyclotomic_roots import positive_scale_binomial
            from just.fuzzing._fuzz_elementary_solve import (
                parallel_min_roots,
                singular_product_roots,
            )

            if (
                exact := positive_scale_binomial(m, eq, x, result)
                or singular_product_roots(m, eq, x, result)
                or parallel_min_roots(m, eq, x, result)
            ) is not None:
                return [exact]
        if kw.get("set") and isinstance(result, tuple) and len(result) == 2:
            if list(result[0]) != [x]:
                return [unknown("unsupported set result variables")]
            roots = [r[0] for r in result[1] if len(r) == 1]
        else:
            roots = result if isinstance(result, (list, tuple, set)) else [result]
            roots = [r.get(x) if isinstance(r, dict) else r for r in roots]

        if recover and eq.has(m.Piecewise):
            exact = intervals.roots(m, eq, x, roots)
            if exact is not None:
                return [exact]

        def root_verdict(r):
            if not isinstance(r, m.Expr):
                return unknown("unsupported solution carrier")
            row = v.check_solution(eq, x, r)
            if recover and row["kind"] == "unknown":
                refined = fallback.symbolic_root(m, eq, x, r)
                if refined is not None:
                    return {**refined, "recovery": row["reason"]}
            return fallback.require_exact(row)

        rows = [root_verdict(r) for r in roots]
        if not fallback.complete_rational_roots(m, eq, x, roots):
            rows.append(unknown("complete solution set not established"))
        return rows
    if family == "dsolve":
        if len(rest) > 1:
            return [unknown("unsupported positional ODE options")]
        candidates = result if isinstance(result, (list, tuple)) else [result]
        return [
            ode(
                m,
                v.check_ode,
                inp,
                r,
                rest[0] if rest else kw.get("func"),
                kw.get("ics") or {},
            )
            for r in candidates
        ] or [unknown("no explicit ODE solutions")]
    return [unknown("unsupported result or input carrier")]


def inverse_error(m, args, kw, error):
    from sympy_bela.sympy.matrices.exceptions import NonInvertibleMatrixError

    from just.fuzzing._fuzz_extended_checks import bad, eliminate, good, rational

    if not isinstance(error, NonInvertibleMatrixError) or kw or len(args) != 1:
        return unknown("no inverse result", "producer-no-value")
    matrix = args[0]
    if not isinstance(matrix, m.MatrixBase) or not 1 <= matrix.rows == matrix.cols <= 8:
        return unknown(
            "no inverse result for bounded square matrix", "producer-no-value"
        )
    rows = [
        [rational(matrix[i, j]) for j in range(matrix.cols)] for i in range(matrix.rows)
    ]
    _, det = eliminate(rows)
    if det:
        return bad("inverse-false-singularity", determinant=str(det))
    return {
        **good(),
        "recovery": "singularity exception confirmed by exact determinant",
    }


def check(m, captures):
    """Retain the first refutation (with witness) and all per-candidate counts."""
    from collections import Counter

    counts = Counter()
    witness = None
    reason = None
    stages, reasons, recovered = Counter(), Counter(), Counter()
    for adapter, op, args, kw, result in captures:
        try:
            if adapter == "python-error":
                rows = [inverse_error(m, args, kw, result)]
            else:
                rows = verdicts(m, op, args, kw, result)
        except (AttributeError, TypeError, ValueError, NotImplementedError) as exc:
            rows = [unknown(f"cannot adapt result: {type(exc).__name__}: {exc}")]
        for row in rows:
            kind = row["kind"]
            counts[kind] += 1
            if "recovery" in row:
                recovered[row["recovery"]] += 1
            if kind == "unknown":
                reason = row.get("reason")
                stages[row.get("stage", "checker")] += 1
                reasons[reason] += 1
            if kind == "refuted" and witness is None:
                witness = {
                    "obligation": row["obligation"],
                    "adapter": adapter,
                    "counterexample": repr(row["counterexample"]),
                    "result": repr(result),
                }
    if witness:
        return {"kind": "refuted", "counts": dict(counts), **witness}
    if not counts:
        return unknown("no producer result", "producer-no-value")
    kind = (
        "unknown"
        if counts["unknown"]
        else (
            "certified-at-points"
            if counts["certified-at-points"]
            else "proven-by-exact-check"
        )
    )
    return {
        "kind": kind,
        "counts": dict(counts),
        "unknown_stages": dict(stages),
        "unknown_reasons": dict(reasons),
        "recovered": dict(recovered),
        **({"reason": reason} if reason else {}),
    }


def refuted(row):
    return isinstance(row, dict) and row.get("kind") == "refuted"
