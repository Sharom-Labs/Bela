"""Check bounded first- and second-order formal jets, not their values away from the centre."""


def complex_power_residual(coefficients, forcing, poly, d, cutoff, s):
    """Grade complex powers by their real part on the right-hand chart."""

    def terms(expr):
        for term in s.Add.make_args(s.expand(expr)):
            exponent = term.as_powers_dict().get(d, s.S.Zero)
            coeff = s.powsimp(term / d**exponent, force=True)
            if d in coeff.free_symbols:
                # Expansion can distribute a common complex power into an
                # additive denominator. Factor that power back out before grading.
                term = s.factor_terms(term)
                exponent = term.as_powers_dict().get(d, s.S.Zero)
                coeff = s.powsimp(term / d**exponent, force=True)
            if d in coeff.free_symbols or not exponent.is_number:
                raise ValueError("not a finite power sum")
            yield exponent, coeff

    def truncate(expr, depth):
        return expr.series(d, 0, int(depth)).removeO()

    try:
        exponents = [e for e, _ in terms(poly)]
        lower = min(s.floor(s.re(e)) for e in exponents)
        depth = int(cutoff) - lower + len(coefficients) - 1
        if not -12 <= lower <= 24 or not -12 <= depth <= 48:
            return None
        residual = truncate(forcing, cutoff)
        for k, coefficient in enumerate(coefficients):
            if coefficient:
                residual += truncate(coefficient, depth) * poly.diff(d, k)
        values = {}
        for exponent, value in terms(residual):
            if s.re(exponent) < cutoff:
                values[exponent] = values.get(exponent, 0) + value
        return s.Add(*(s.cancel(v) * d**e for e, v in values.items()))
    except (ValueError, TypeError, NotImplementedError, RecursionError):
        return None


def exponential_jet(ode, solution, func, ics, s):
    """Check two distinct exponential scales on the positive local chart.

    The order term is relative to each scale. After dividing by that
    scale, differentiating multiplies the unknown tail by at most a
    finite Laurent pole. Keep the worst such pole in the cutoff.
    """
    unknown = {"verdict": "unknown", "reason": "unsupported exponential jet"}
    if ics:
        return unknown
    rhs = solution.rhs
    orders = rhs.atoms(s.Order)
    if len(orders) != 1:
        return unknown
    (tail,) = orders
    x = func.args[0]
    if tail.variables != (x,) or len(tail.point) != 1:
        return unknown
    point = tail.point[0]
    n = tail.getn()
    if not n.is_Integer or not 3 <= n <= 12:
        return unknown
    d = s.Dummy("local", positive=True)
    residual = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    f0, f1, f2 = [func.diff(x, k) for k in range(3)]
    linear = s.Poly(residual, f0, f1, f2)
    if linear.total_degree() != 1 or linear.TC() != 0:
        return unknown
    a, b, c = [linear.coeff_monomial(f).subs(x, point + d) for f in (f2, f1, f0)]
    if not a:
        return unknown
    phases = set()
    verdicts = []
    for branch in s.Add.make_args(rhs):
        factors = list(s.Mul.make_args(branch))
        polys = [t for t in factors if t.has(s.Order)]
        if len(polys) != 1 or polys[0].getO() != tail:
            return unknown
        (poly,) = polys
        factors.remove(poly)
        gauge = s.Mul(*factors).subs(x, point + d)
        exp_factors = [v for v in s.Mul.make_args(gauge) if v.func == s.exp]
        if len(exp_factors) > 1:
            return unknown
        phase = exp_factors[0].args[0] if exp_factors else s.S.Zero
        if phase in phases:
            return unknown
        phases.add(phase)
        derivative = phase.diff(d) + gauge.as_powers_dict().get(d, s.S.Zero) / d
        actual = s.cancel(s.diff(gauge, d) / gauge - derivative)
        if actual != 0:
            return unknown
        # Use the original equation's coefficients, gauged by explicit
        # differentiation, before expanding the residual.
        A = s.cancel(a)
        B = s.cancel(b + 2 * a * derivative)
        C = s.cancel(c + b * derivative + a * (derivative.diff(d) + derivative**2))
        cutoff = n + min(t.leadterm(d)[1] - k for k, t in ((2, A), (1, B), (0, C)) if t)
        amplitude = poly.removeO().subs(x, point + d)
        checked = complex_power_residual([C, B, A], s.S.Zero, amplitude, d, cutoff, s)
        if checked is None:
            return unknown
        verdicts.append(str(checked))
    if len(phases) != 2 or not any(phases):
        return unknown
    return {
        "verdict": "checked_jet" if all(v == "0" for v in verdicts) else "unknown",
        "scale_residuals": verdicts,
        "centre": str(point),
    }


def symbolic_frobenius_residual(ode, solution, func, ics, s):
    """Check a piecewise relative jet over the formal Taylor coefficient field."""
    from sympy.core.function import AppliedUndef
    from sympy.polys.rings import ring

    unknown = {"verdict": "unknown", "reason": "unsupported symbolic Frobenius jet"}
    rhs = solution.rhs
    tails = rhs.atoms(s.Order)
    if ics or len(tails) != 1:
        return unknown
    (tail,) = tails
    (x,) = func.args
    if tail.variables != (x,):
        return unknown
    point = tail.point[0]
    n = tail.getn()
    if not n.is_Integer or not 3 <= n <= 6:
        return unknown
    n = int(n)
    ode = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    f0, f1, f2 = (func.diff(x, k) for k in range(3))
    linear = s.Poly(ode, f0, f1, f2)
    if linear.total_degree() != 1 or linear.TC() != 0:
        return unknown
    z = x - point
    lead = linear.coeff_monomial(f2)
    if not lead:
        return unknown
    p = s.cancel(z * linear.coeff_monomial(f1) / lead)
    q = s.cancel(z**2 * linear.coeff_monomial(f0) / lead)
    if not all(isinstance(a, AppliedUndef) and a.args == (x,) for a in (p, q)):
        return unknown
    # If the same coefficient function supplies both slots, this checker
    # cannot use independent Taylor coefficients for the two slots.
    if p == q:
        return unknown
    b = p.subs(x, point) - 1
    q0 = q.subs(x, point)
    disc = b**2 - 4 * q0
    if len(rhs.args) != n + 2:
        return unknown
    z0 = s.Dummy("local", positive=True)
    L = s.Dummy("log")
    centre = {x: point + z0}
    constants = sorted(rhs.free_symbols - ode.free_symbols - {x}, key=str)
    if len(constants) != 2:
        return unknown
    v = s.Dummy("b")
    d = s.Dummy("gap")
    p0 = p.subs(x, point)
    pc = [s.Dummy("p") for _ in range(n)]
    qc = [s.Dummy("q") for _ in range(n)]
    coeffs = {}
    for j, (pj, qj) in enumerate(zip(pc, qc), 1):
        coeffs[p.diff(x, j).subs(x, point)] = s.factorial(j) * pj
        coeffs[q.diff(x, j).subs(x, point)] = s.factorial(j) * qj
    for gap, arm in enumerate(rhs.args):
        body, condition = arm.args
        if gap <= n:
            if not isinstance(condition, s.Equality):
                return unknown
            if (
                s.expand(condition.lhs - condition.rhs - (disc - gap**2)) != 0
                and s.expand(condition.rhs - condition.lhs - (disc - gap**2)) != 0
            ):
                return unknown
            delta = s.Integer(gap)
        else:
            if condition != s.true:
                return unknown
            delta = d
        subs = {**coeffs, p0: v + 1, q0: (v * v - delta * delta) / 4}
        modes = [body.coeff(constant) for constant in constants]
        if s.Add(*(c * mode for c, mode in zip(constants, modes, strict=True))) != body:
            return unknown
        for index, mode in enumerate(modes):
            factors = list(s.Mul.make_args(mode))
            amplitudes = [f for f in factors if f.has(s.Order)]
            if len(amplitudes) != 1:
                return unknown
            (amp,) = amplitudes
            factors.remove(amp)
            if amp.getO() != tail:
                return unknown
            gauge = s.Mul(*factors).xreplace(centre)
            exponent = gauge.as_powers_dict().get(z0, s.S.Zero)
            root = (-v + (delta if index == 0 else -delta)) / 2

            def transformed(e, delta=delta, subs=subs):
                return e.xreplace({s.sqrt(disc): delta}).xreplace(subs)

            if gauge != z0**exponent or s.cancel(transformed(exponent) - root) != 0:
                return unknown
            # Denominators are univariate in the gap. Keep all Taylor
            # coefficients in the sparse polynomial ring over that field.
            domain = s.QQ if gap <= n else s.QQ.frac_field(d)
            R, *_ = ring([z0, L, v, *pc, *qc], domain)
            try:
                amplitude = (
                    transformed(amp.removeO()).xreplace(centre).xreplace({s.log(z0): L})
                )
                poly = R.from_expr(amplitude)
                r0 = R.from_expr(root)
                vs = R.from_expr(v)
                qzero = R.from_expr((v * v - delta * delta) / 4)
            except (ValueError, ZeroDivisionError):
                return unknown
            a = [[R.zero, R.zero] for _ in range(n + 1)]
            for (j, ell, *rest), value in poly.items():
                if j > n or ell > 1:
                    return unknown
                a[j][ell][(0, 0, *rest)] = value
            expected = [R.zero, R.one] if index == 1 and delta == 0 else [R.one, R.zero]
            if a[0] != expected:
                return unknown
            pp = [R.from_expr(vj) for vj in pc]
            qq = [R.from_expr(vj) for vj in qc]
            for j in range(n):
                r = r0 + j
                diagonal = r * r + vs * r + qzero
                plain = diagonal * a[j][0] + (2 * r + vs) * a[j][1]
                logs = diagonal * a[j][1]
                for i in range(1, j + 1):
                    factor = pp[i - 1] * (r - i) + qq[i - 1]
                    plain += factor * a[j - i][0] + pp[i - 1] * a[j - i][1]
                    logs += factor * a[j - i][1]
                if plain or logs:
                    return {
                        "verdict": "wrong",
                        "reason": f"nonzero coefficient at degree {j} in stratum {gap}",
                    }
    return {
        "verdict": "checked_jet",
        "centre": str(point),
        "formal_coefficient_field": True,
    }


def formal_jet(ode, solution, func, ics, s):
    if not isinstance(solution, s.Equality) or solution.lhs != func:
        return {"verdict": "unknown", "reason": "not an explicit scalar jet"}
    series = solution.rhs
    if isinstance(series, s.Piecewise) and series.has(s.Order):
        return symbolic_frobenius_residual(ode, solution, func, ics, s)
    terms = series.getO()
    if terms is None and series.has(s.Order):
        return exponential_jet(ode, solution, func, ics, s)
    if terms is None or len(terms.variables) != 1 or func.args != terms.variables:
        return {"verdict": "unknown", "reason": "unsupported order term"}
    x = terms.variables[0]
    point = terms.point[0]
    n = terms.getn()
    if not n.is_Integer or not -12 <= n <= 24:
        return {"verdict": "unknown", "reason": "unsupported jet depth"}
    # Positive local coordinate for complex powers, where x**r means
    # exp(r*log(x)) on a right-hand interval.
    complex_modes = any(
        power.exp.is_number and power.exp.is_real is False
        for power in series.removeO().atoms(s.Pow)
        if power.base == x - point
    )
    d = s.Dummy("jet", positive=True) if complex_modes else s.Dummy("jet")
    shift = {x: point + d}
    residual = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    order = max(
        (deriv.derivative_count for deriv in residual.atoms(s.Derivative)),
        default=0,
    )
    if order not in (1, 2):
        return {"verdict": "unknown", "reason": "unsupported ODE order"}
    dependent = [func.diff(x, i) for i in range(order + 1)]
    try:
        linear = s.Poly(residual, *dependent)
    except s.PolynomialError:
        return {"verdict": "unknown", "reason": "nonpolynomial jet equation"}
    coefficients = [linear.coeff_monomial(f) for f in dependent]
    if any(a.has(func) for a in linear.coeffs()):
        return {"verdict": "unknown", "reason": "nonpolynomial coefficient"}
    poly = series.removeO().xreplace(shift)
    if linear.total_degree() == 1 and coefficients[-1]:
        # Differentiating the unknown tail lowers its valuation by at most i.
        cutoff = min(
            n - i + s.cancel(a.xreplace(shift)).leadterm(d)[1]
            for i, a in enumerate(coefficients)
            if a != 0
        )
        r = s.Add(
            *(a.xreplace(shift) * poly.diff(d, i) for i, a in enumerate(coefficients))
        ) + linear.TC().xreplace(shift)
    elif order == 1 and 2 <= linear.total_degree() <= 4 and len(linear.terms()) <= 16:
        # Independent formal perturbations conservatively bound y's tail and
        # its derivative. Expanding in them captures nonlinear products without
        # presuming the first variation has full rank at the centre.
        error = s.Dummy("value_tail"), s.Dummy("slope_tail")
        repl = {
            **shift,
            dependent[0]: poly + error[0],
            dependent[1]: poly.diff(d) + error[1],
        }
        perturbation = s.Poly(residual.xreplace(repl), *error)
        contributions = [
            a * n + b * (n - 1) + s.cancel(value).leadterm(d)[1]
            for (a, b), value in perturbation.terms()
            if (a or b) and s.cancel(value) != 0
        ]
        if not contributions:
            return {"verdict": "unknown", "reason": "degenerate nonlinear jet equation"}
        cutoff = min(contributions)
        r = perturbation.TC()
    else:
        return {"verdict": "unknown", "reason": "unsupported nonlinear jet equation"}
    if not cutoff.is_Integer or not -12 <= cutoff <= 36:
        return {"verdict": "unknown", "reason": "unsupported residual valuation"}
    if complex_modes and linear.total_degree() == 1 and not ics:
        truncated = complex_power_residual(
            [a.xreplace(shift) for a in coefficients],
            linear.TC().xreplace(shift),
            poly,
            d,
            cutoff,
            s,
        )
        if truncated is None:
            return {"verdict": "unknown", "reason": "unsupported complex-power jet"}
    else:
        truncated = s.simplify(r.series(d, 0, int(cutoff)).removeO())
    result = {
        "verdict": "unknown",
        "cutoff": int(cutoff),
        "residual": str(truncated),
        "centre": str(point),
    }
    if truncated != 0:
        # A symbolic failure alone is not a certificate. A nonzero rational
        # coefficient after specialization is, provided coefficients stay regular.
        params = sorted(truncated.free_symbols - {d}, key=str)
        for k in (1, 2, 3):
            values = dict(zip(params, [s.Integer(k + i) for i in range(len(params))]))
            witness = s.simplify(truncated.subs(values))
            if witness.has(s.zoo, s.nan, s.oo, -s.oo):
                continue
            try:
                atoms = s.Add.make_args(s.expand(witness))
                cert = [(a.as_coeff_exponent(d)) for a in atoms]
                # Do not specialize ODE parameters: they could change local rank.
                if (
                    not set(params).intersection(residual.free_symbols)
                    and all(c.is_Rational and p.is_Rational for c, p in cert)
                    and any(c != 0 and p < cutoff for c, p in cert)
                ):
                    return {**result, "verdict": "wrong", "witness": str(witness)}
            except (TypeError, ValueError):
                continue
        return result
    if ics:
        trial = s.Lambda(x, series.removeO())
        for cond, value in ics.items():
            # Only initial data at the expansion point are known from a jet.
            if isinstance(cond, s.Subs):
                if (
                    cond.point != (point,)
                    or not isinstance(cond.expr, s.Derivative)
                    or cond.expr.derivative_count >= n
                ):
                    return {**result, "reason": "unsupported jet condition"}
            elif cond.args != (point,):
                return {**result, "reason": "condition outside jet centre"}
            error = s.simplify(cond.subs(func.func, trial).doit() - value)
            if error != 0:
                return {
                    **result,
                    "condition_residual": str(error),
                    "verdict": "wrong" if error.is_Rational else "unknown",
                }
    return {**result, "verdict": "checked_jet"}


def verify_jet(ode, solution, func, ics, s, *, requested_n=None, requested_centre=None):
    """Replay verdict: a vanishing formal residual alone is not a family proof."""
    from .ode_analytic_jet import analytic_jet
    from .ode_family import linear_family
    from .ode_indicial_family import indicial_family
    from .ode_irregular_family import irregular_family

    if requested_n is not None or requested_centre is not None:
        orders = solution.atoms(s.Order) if isinstance(solution, s.Equality) else set()
        if not orders or any(
            (requested_n is not None and (o.getn() >= requested_n) is not s.true)
            or (requested_centre is not None and o.point != (requested_centre,))
            for o in orders
        ):
            return {
                "verdict": "unknown",
                "reason": "jet does not meet requested depth or centre",
            }

    if analytic_jet(ode, solution, func, ics, s):
        return {"verdict": "checked_jet", "certificate": "ordinary_recurrence"}
    if (
        isinstance(solution, s.Equality)
        and solution.has(s.exp)
        and irregular_family(ode, solution, func, ics, s)
    ):
        return {"verdict": "checked_jet", "certificate": "two_scale_recurrence"}
    if indicial_family(ode, solution, func, ics, s):
        return {
            "verdict": "checked_jet",
            "certificate": "nonresonant_indicial_recurrence",
        }
    evidence = formal_jet(ode, solution, func, ics, s)
    if evidence["verdict"] == "checked_jet":
        if linear_family(ode, solution, func, ics, s, jet=True):
            return {**evidence, "certificate": "polynomial_initial_data"}
        return {**evidence, "verdict": "jet_residual_only"}
    return evidence
