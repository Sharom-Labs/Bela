"""Exact residual and left initial data for finite unit-slope impulse IVPs."""


def impulse_residual(ode, solution, func, ics, s):
    residual = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    if (
        not residual.has(s.DiracDelta)
        or not isinstance(solution, s.Equality)
        or solution.lhs != func
        or len(func.args) != 1
    ):
        return None
    x = func.args[0]
    y = solution.rhs

    def reduce_deltas(expr):
        terms = []
        for term in s.Add.make_args(s.expand(expr)):
            deltas = term.atoms(s.DiracDelta)
            if not deltas:
                terms.append(term)
                continue
            if len(deltas) != 1:
                return None
            (delta,) = deltas
            arg = delta.args[0]
            n = delta.args[1] if len(delta.args) == 2 else 0
            if s.diff(arg, x) != 1 or n not in (0, 1):
                return None
            weight = term.coeff(delta)
            point = -arg.subs(x, 0)
            if weight * delta != term or weight.has(
                s.DiracDelta, s.Heaviside, s.Piecewise
            ):
                return None
            terms.append(weight.subs(x, point) * delta)
            if n == 1:
                terms.append(-s.diff(weight, x).subs(x, point) * s.DiracDelta(arg))
        reduced = s.Add(*terms)
        # Combine harmonic products only after substituting the delta weights
        # at their support; the regular forcing can be in a different basis.
        if reduced != 0 and reduced.has(s.sin, s.cos):
            reduced = s.trigsimp(reduced, method="fu")
        return s.simplify(reduced)

    jets = {
        d: s.diff(y, *d.variable_count)
        for d in residual.atoms(s.Derivative)
        if d.expr == func
    }
    reduced = reduce_deltas(residual.xreplace({func: y, **jets}))
    if reduced != 0:
        if reduced is not None:
            if reduced.is_Rational:
                return {"verdict": "wrong_distribution", "residual": str(reduced)}
            deltas = sorted(reduced.atoms(s.DiracDelta), key=str)
            if deltas:
                try:
                    polynomial = s.Poly(reduced, *deltas)
                except s.PolynomialError:
                    return None
                if (
                    polynomial.total_degree() == 1
                    and polynomial.TC() == 0
                    and all(coef.is_Rational for coef in polynomial.coeffs())
                ):
                    return {"verdict": "wrong_distribution", "residual": str(reduced)}
        return None
    for condition, value in (ics or {}).items():
        if condition.func == func.func and len(condition.args) == 1:
            point = condition.args[0]
            expr = y
        elif (
            isinstance(condition, s.Subs)
            and condition.variables == (x,)
            and condition.expr == s.diff(func, x)
        ):
            point = condition.point[0]
            expr = s.diff(y, x)
        else:
            return None
        # The pre-impulse branch is the left trace. Remove distributions
        # before taking this trace; no pointwise value of a delta is used.
        expr = expr.xreplace(dict.fromkeys(expr.atoms(s.DiracDelta), s.S.Zero))
        at = expr.xreplace(
            {
                step: s.S.Zero
                if (step.args[0].subs(x, point)).is_zero
                and s.diff(step.args[0], x) == 1
                else step
                for step in expr.atoms(s.Heaviside)
            }
        )
        error = s.simplify(at.subs(x, point) - value)
        if error != 0:
            if error.is_Rational:
                return {
                    "verdict": "wrong_distribution",
                    "condition": str(condition),
                    "condition_residual": str(error),
                }
            return None
    return {
        "verdict": "checked_distribution",
        "residual": "0",
        "initial_values": "left_trace",
    }
