"""Formal two-scale families for rational scalar second-order operators."""

from .ode_family import _linear_problem, _polynomial


def rational_euler_operator(ode, f, s):
    if (
        f is None
        or len(f.args) != 1
        or not f.args[0].is_Symbol
        or isinstance(ode, (tuple, list))
    ):
        return None
    # Admit rational coefficients by multiplying by a common polynomial
    # denominator; this changes no germ on the punctured chart.
    residual = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    (x,) = f.args
    terms = {f.diff(x, i) for i in range(3)}

    def rational_operator(value):
        if _polynomial(value, {x, *terms}, s):
            return True
        if value.func in (s.Add, s.Mul):
            return all(rational_operator(v) for v in value.args)
        return bool(
            value.is_Pow
            and value.exp.is_Integer
            and value.exp < 0
            and _polynomial(value.base, {x}, s)
        )

    sides = ode.args if isinstance(ode, s.Equality) else (ode,)
    if not all(rational_operator(side) for side in sides):
        return None
    normalized = s.together(residual).as_numer_denom()[0]
    problem = _linear_problem(normalized, f, s)
    if problem is None:
        return None
    r, x, terms, lead = problem
    if len(terms) != 3 or not lead:
        return None
    p = s.Poly(r, *terms)
    if p.TC() != 0:
        return None
    return x, p.coeff_monomial(terms[1]) / lead, p.coeff_monomial(terms[0]) / lead


def irregular_family(ode, answer, f, ics, s):
    if (
        ics
        or isinstance(ode, (list, tuple))
        or not isinstance(answer, s.Equality)
        or answer.lhs != f
        or len(f.args) != 1
        or not f.args[0].is_Symbol
    ):
        return False
    operator = rational_euler_operator(ode, f, s)
    if operator is None:
        return False
    x, first, zero = operator
    tails = answer.rhs.atoms(s.Order)
    if len(tails) != 1:
        return False
    (tail,) = tails
    if tail.variables != (x,) or len(tail.point) != 1:
        return False
    (a,) = tail.point
    n = tail.getn()
    if (
        not a.is_Rational
        or not n.is_Integer
        or not 3 <= n <= 12
        or tail.expr != (x - a) ** n
    ):
        return False
    constants = answer.rhs.free_symbols - {x}
    if len(constants) != 2 or any(
        c.assumptions0 != s.Symbol("_c").assumptions0 for c in constants
    ):
        return False
    modes = [answer.rhs.coeff(c) for c in constants]
    if (
        s.Add(*(c * mode for c, mode in zip(constants, modes, strict=True)))
        != answer.rhs
    ):
        return False
    z = s.Dummy("z", positive=True)
    w = s.Dummy("w", positive=True)
    shift = {x: a + z}
    b = z * first.xreplace(shift) - 1
    c = z**2 * zero.xreplace(shift)
    for ramification in (1, 2):
        phases = []
        for mode in modes:
            factors = list(s.Mul.make_args(mode))
            tails_in_mode = [v for v in factors if v.has(s.Order)]
            if len(tails_in_mode) != 1 or tails_in_mode[0].getO() != tail:
                break
            amp = tails_in_mode[0]
            factors.remove(amp)
            gauge = s.Mul(*factors).xreplace(shift).subs(z, w**ramification)
            exp_factors = [v for v in s.Mul.make_args(gauge) if v.func == s.exp]
            if len(exp_factors) > 1:
                break
            phase = exp_factors[0].args[0] if exp_factors else s.S.Zero
            exponent = gauge.as_powers_dict().get(w, s.S.Zero)
            if not exponent.is_Rational or gauge != w**exponent * s.exp(phase):
                break
            try:
                negative = s.Poly(phase.subs(w, 1 / w), w, domain=s.QQ)
                series = s.Poly(
                    amp.removeO().xreplace(shift).subs(z, w**ramification),
                    w,
                    domain=s.QQ,
                )
            except (s.PolynomialError, s.polys.polyerrors.CoercionFailed):
                break
            if negative.nth(0) != 0 or not series.nth(0):
                break
            depth = int(n) * ramification
            if series.degree() >= depth or negative.degree() > 8:
                break
            u = series.as_expr()
            theta = lambda value: w * value.diff(w)
            beta = exponent + theta(phase)
            B = ramification * b.subs(z, w**ramification)
            C = ramification**2 * c.subs(z, w**ramification)
            B1 = s.cancel(B + 2 * beta)
            C1 = s.cancel(C + B * beta + beta**2 + theta(beta))

            def valuation(value):
                if not value:
                    return s.oo
                num, den = s.cancel(value).as_numer_denom()
                return min(s.Poly(num, w).monoms())[0] - min(s.Poly(den, w).monoms())[0]

            m = -valuation(B1)
            # After shifting by w**m the pivot in every degree k>0 is
            # k*lc(B1), never zero. The amplitude extends uniquely for
            # each leading constant; coefficient zero is automatic.
            if not 1 <= m <= 8 or valuation(C1) <= -m:
                break
            if valuation(theta(theta(u)) + B1 * theta(u) + C1 * u) < depth - m:
                break
            phases.append(phase)
        # Distinct polar parts are formally independent, regardless of
        # their behaviour along the chosen positive local chart.
        if len(phases) == 2 and phases[0] != phases[1]:
            return True
    return False
