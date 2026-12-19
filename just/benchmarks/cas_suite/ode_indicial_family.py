"""Complete nonresonant Frobenius jets on the positive local chart."""

from .ode_irregular_family import rational_euler_operator


def indicial_family(ode, solution, func, ics, s):
    if ics or not isinstance(solution, s.Equality) or solution.lhs != func:
        return False
    if not solution.rhs.is_Add or solution.rhs.has(s.log, s.exp, s.Piecewise):
        return False
    tail = solution.rhs.getO()
    if tail is None or len(tail.variables) != 1 or len(tail.point) != 1:
        return False
    (x,), (a,) = tail.variables, tail.point
    n = tail.getn()
    if (
        not a.is_Rational
        or not n.is_Integer
        or not 2 <= n <= 24
        or tail.expr != (x - a) ** n
    ):
        return False
    constants = sorted(solution.rhs.free_symbols - {x}, key=s.default_sort_key)
    if len(constants) != 2 or any(
        c.assumptions0 != s.Symbol("_c").assumptions0 for c in constants
    ):
        return False
    rhs = solution.rhs.removeO()
    modes = [rhs.coeff(c) for c in constants]
    if s.Add(*(c * mode for c, mode in zip(constants, modes, strict=True))) != rhs:
        return False
    operator = rational_euler_operator(ode, func, s)
    if operator is None or operator[0] != x:
        return False
    _, first, zero = operator
    z = s.Dummy("z", positive=True)
    shift = {x: a + z}
    p = s.cancel(z * first.xreplace(shift) - 1)
    q = s.cancel(z**2 * zero.xreplace(shift))
    p0, q0 = (v.subs(z, 0) for v in (p, q))
    if not p0.is_Rational or not q0.is_Rational:
        return False
    # Rational p and q analytic at zero imply the indicial polynomial
    # r**2+p0*r+q0 determines every pivot in the Frobenius chain.
    d = p0**2 - 4 * q0
    if d == 0 or s.sqrt(d).is_integer is not False:
        return False
    roots = [(-p0 + s.sqrt(d)) / 2, (-p0 - s.sqrt(d)) / 2]
    seen = set()
    for mode in modes:
        shifted = mode.xreplace(shift)
        root, polynomial = None, None
        for candidate in roots:
            if candidate in seen or (s.re(candidate) < n) is not s.true:
                continue
            quot = s.expand(s.powsimp(s.expand(shifted * z ** (-candidate))))
            try:
                poly = s.Poly(quot, z, extension=True)
            except (s.PolynomialError, s.polys.polyerrors.CoercionFailed):
                continue
            if not poly.nth(0) or not all(
                c.is_algebraic is True for c in poly.all_coeffs()
            ):
                continue
            root, polynomial = candidate, poly
            break
        if root is None:
            return False
        seen.add(root)
        depth = s.ceiling(n - s.re(root))
        if not depth.is_Integer or not 1 <= depth <= 32:
            return False
        # Only coefficients strictly below the absolute O(z**n) matter.
        u = s.Add(*(polynomial.nth(i) * z**i for i in range(int(depth))))
        theta = lambda value, root=root: z * value.diff(z) + root * value
        residual = s.cancel(theta(theta(u)) + p * theta(u) + q * u, extension=True)
        if residual:
            num, den = residual.as_numer_denom()
            if den.subs(z, 0) == 0 or min(s.Poly(num, z).monoms())[0] < depth:
                return False
    return True
