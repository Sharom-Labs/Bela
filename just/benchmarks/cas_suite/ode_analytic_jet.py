"""Exact recurrence certificate at a regular analytic centre."""

from .ode_family import _initial_data, _polynomial


def analytic_jet(ode, answer, f, ics, s):
    if (
        f is None
        or len(f.args) != 1
        or not isinstance(answer, s.Equality)
        or answer.lhs != f
    ):
        return False
    (x,) = f.args
    tail = answer.rhs.getO()
    if tail is None or tail.variables != (x,) or len(tail.point) != 1:
        return False
    (a,) = tail.point
    n = tail.getn()
    if (
        not a.is_Rational
        or not n.is_Integer
        or not 2 <= n <= 24
        or tail.expr != (x - a) ** n
    ):
        return False
    if isinstance(ode, (tuple, list)):
        return False
    r = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    derivatives = r.atoms(s.Derivative)
    if not derivatives or any(
        d.expr != f or set(d.variables) != {x} for d in derivatives
    ):
        return False
    order = max(d.derivative_count for d in derivatives)
    if order not in (1, 2) or n < order:
        return False
    terms = [f.diff(x, k) for k in range(order + 1)]
    # Only entire coefficients built from polynomial syntax and entire
    # elementary functions of rational polynomials. No canceled holes.
    sides = ode.args if isinstance(ode, s.Equality) else (ode,)
    atoms = {
        v
        for side in sides
        for v in side.atoms(s.sin, s.cos, s.exp)
        if _polynomial(v.args[0], {x}, s)
    }
    if not all(_polynomial(side, {x, *terms, *atoms}, s) for side in sides):
        return False
    if len(atoms) > 8 or s.count_ops(r) > 160:
        return False
    p = s.Poly(r, *terms)
    if p.total_degree() != 1:
        return False
    coeffs = [p.coeff_monomial(t) for t in terms]
    if coeffs[-1].subs(x, a).is_zero is not False:
        return False
    initial = _initial_data(ics, f, x, s)
    if initial is None:
        return False
    data, centre = initial
    if (centre is not None and centre != a) or not set(data) <= set(range(order)):
        return False
    rhs = answer.rhs.removeO()
    parameters = set().union(*(v.free_symbols for v in data.values()))
    free = [i for i in range(order) if i not in data]
    consts = sorted(rhs.free_symbols - parameters - {x}, key=s.default_sort_key)
    if len(consts) != len(free) or any(
        c.assumptions0 != s.Symbol("_c").assumptions0 for c in consts
    ):
        return False
    if not _polynomial(rhs, {x, *parameters, *consts}, s):
        return False
    z = s.Dummy("z")
    polynomial = s.Poly(rhs.subs(x, a + z), z)
    u = [polynomial.nth(i) for i in range(int(n))]
    start = [s.factorial(i) * u[i] for i in range(order)]
    if any(s.expand(start[i] - value) != 0 for i, value in data.items()):
        return False
    if consts:
        if s.Poly(rhs, *consts).total_degree() != 1:
            return False
        determinant = s.Matrix([[start[i].diff(c) for c in consts] for i in free]).det()
        if not determinant.is_Rational or determinant == 0:
            return False
    # Check the triangular coefficient system; each pivot is a nonzero
    # factorial multiple of the leading coefficient at the centre.
    depth = int(n) - order

    def coeffs_at_point(expr):
        values = []
        for i in range(depth):
            values.append(expr.subs(x, a) / s.factorial(i))
            expr = expr.diff(x)
        return values

    table = [coeffs_at_point(c) for c in coeffs]
    forcing = coeffs_at_point(p.TC())
    return all(
        s.expand(
            forcing[j]
            + sum(
                table[k][j - i] * u[i + k] * s.rf(i + 1, k)
                for k in range(order + 1)
                for i in range(j + 1)
            )
        )
        == 0
        for j in range(depth)
    )
