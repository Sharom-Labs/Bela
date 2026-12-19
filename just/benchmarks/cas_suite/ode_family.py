"""Conservative whole-family certificates, separate from residual evidence."""


def _polynomial(expr, generators, s):
    """Recognize the uncancelled rational polynomial syntax, without holes."""
    if expr in generators or expr.is_Rational:
        return True
    if expr.func in (s.Add, s.Mul):
        return all(_polynomial(arg, generators, s) for arg in expr.args)
    return bool(
        expr.is_Pow
        and expr.exp.is_Integer
        and expr.exp >= 0
        and _polynomial(expr.base, generators, s)
    )


def _linear_problem(ode, f, s):
    from sympy.core.function import AppliedUndef

    if not isinstance(f, AppliedUndef) or len(f.args) != 1:
        return None
    (x,) = f.args
    if not x.is_Symbol or isinstance(ode, (list, tuple)):
        return None
    sides = ode.args if isinstance(ode, s.Equality) else (ode,)
    r = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    ds = r.atoms(s.Derivative)
    if not ds or any(d.expr != f or any(v != x for v in d.variables) for d in ds):
        return None
    order = max(d.derivative_count for d in ds)
    if order not in (1, 2):
        return None
    terms = [f.diff(x, j) for j in range(order + 1)]
    allowed = {x, *terms}
    if not all(_polynomial(side, allowed, s) for side in sides):
        return None
    try:
        p = s.Poly(r, *terms)
    except s.PolynomialError:
        return None
    if p.total_degree() != 1:
        return None
    lead = p.coeff_monomial(terms[-1])
    return r, x, terms, lead


def _initial_data(ics, f, x, s):
    data = {}
    anchor = None
    for condition, value in (ics or {}).items():
        if condition.func == f.func and len(condition.args) == 1:
            point, j = condition.args[0], 0
        elif (
            isinstance(condition, s.Subs)
            and condition.variables == (x,)
            and isinstance(condition.expr, s.Derivative)
            and condition.expr.expr == f
            and all(v == x for v in condition.expr.variables)
        ):
            point, j = condition.point[0], condition.expr.derivative_count
        else:
            return None
        if (
            not point.is_Rational
            or j in data
            or (anchor is not None and point != anchor)
        ):
            return None
        anchor = point
        data[j] = s.sympify(value)
    return data, anchor


def linear_family(ode, answer, f, ics, s, *, jet=False):
    """Certify an affine parametrization of all initial data at a regular point.

    Exact polynomials are entire and the scalar polynomial operator must have
    nonvanishing constant leading coefficient. Jets need only be regular at
    their declared centre. The caller checks their truncated residual.
    """
    problem = _linear_problem(ode, f, s)
    if problem is None or not isinstance(answer, s.Equality):
        return False
    r, x, terms, lead = problem
    order = len(terms) - 1
    initial = _initial_data(ics, f, x, s)
    if initial is None:
        return False
    data, anchor = initial
    if not set(data) <= set(range(order)):
        return False
    rhs = answer.rhs if answer.lhs == f else None
    if rhs is None:
        # Only directly invert guarded principal functions of f minus a
        # polynomial. No squaring an unguarded equation or eliminating log.
        u = s.Dummy("dependent")
        lhs, value = answer.lhs.xreplace({f: u}), answer.rhs
        if jet or not (len(data) == order == 1 and value.is_finite is True):
            return False
        if lhs.func == s.log and value.is_real is True:
            argument, target = lhs.args[0], s.exp(value)
        elif lhs.is_Pow and lhs.exp == s.S.Half and value.is_positive is True:
            argument, target = lhs.base, value**2
        else:
            return False
        if (
            not _polynomial(argument, {u, x}, s)
            or argument.diff(u) != 1
            or target.is_positive is not True
        ):
            return False
        rhs = target - argument.xreplace({u: s.S.Zero})
    if jet:
        tail = rhs.getO()
        if tail is None or tail.variables != (x,) or len(tail.point) != 1:
            return False
        (point,) = tail.point
        if not point.is_Rational or (anchor is not None and anchor != point):
            return False
        n = tail.getn()
        if not n.is_Integer or n < order or tail.expr != (x - point) ** n:
            return False
        rhs = rhs.removeO()
    else:
        point = anchor if anchor is not None else s.S.Zero
        if x in lead.free_symbols:
            return False
    constants = sorted(rhs.free_symbols - {x}, key=s.default_sort_key)
    if lead.subs(x, point).is_zero is not False or not _polynomial(
        rhs, {x, *constants}, s
    ):
        return False
    free = [j for j in range(order) if j not in data]
    if len(constants) != len(free) or any(
        not c.is_Symbol
        or c.assumptions0
        not in (
            s.Symbol("_constant").assumptions0,
            s.Symbol("_constant", real=True).assumptions0,
        )
        for c in constants
    ):
        return False
    # Do not infer completeness over a complex chart from real-only constants.
    if not x.is_real and any(c.is_real is True for c in constants):
        return False
    if constants:
        try:
            if s.Poly(rhs, *constants).total_degree() != 1:
                return False
        except s.PolynomialError:
            return False
    values = [rhs.diff(x, j) for j in range(order + 1)]
    if any(
        s.expand(values[j].subs(x, point) - value) != 0 for j, value in data.items()
    ):
        return False
    if (
        free
        and s.Matrix(
            [[values[j].diff(c).subs(x, point) for c in constants] for j in free]
        )
        .det()
        .is_zero
        is not False
    ):
        return False
    return jet or s.expand(r.xreplace(dict(zip(terms, values, strict=True)))) == 0
