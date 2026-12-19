"""Exact root obligations for elementary branch and domain cases."""

from just.fuzzing._fuzz_extended_checks import bad, good


def parallel_min_roots(m, expr, x, got):
    if type(x) is not m.Symbol or not isinstance(got, (list, tuple)):
        return None
    if x._assumptions_orig not in ({}, {"real": True}):
        return None
    pieces = expr.atoms(m.Min)
    if len(pieces) != 1:
        return None
    (minimum,) = pieces
    if len(minimum.args) != 2 or x not in minimum.args:
        return None
    (other,) = (a for a in minimum.args if a != x)
    symbols = other.free_symbols - {x}
    if len(symbols) != 1:
        return None
    (y,) = symbols
    if (
        type(y) is not m.Symbol
        or y._assumptions_orig not in ({}, {"real": True})
        or other != x + y
    ):
        return None
    shift = expr - minimum
    params = {str(y): -1}
    if shift.is_Rational:
        offset = shift
    elif shift.func == m.tan and len(shift.args) == 1:
        (z,) = shift.args
        if (
            type(z) is not m.Symbol
            or z in (x, y)
            or z._assumptions_orig not in ({}, {"real": True})
        ):
            return None
        params[str(z)] = 0
        offset = 0
    else:
        return None
    if got:
        # On the regular real domain tan(z), if present, is a finite
        # constant in x. Solve the two parallel branches and include y=0.
        if not all(isinstance(root, m.Expr) for root in got):
            return None
        expected = {
            m.Piecewise((-shift - y, y < 0), (m.nan, True)),
            m.Piecewise((-shift, y >= 0), (m.nan, True)),
        }
        return good() if len(got) == 2 and set(got) == expected else None
    # With y=-1, the minimum is x-1. The chosen real root also
    # avoids every undefined tangent value (z=0).
    return bad("missing-min-solve-branch", parameters=params, root=str(1 - offset))


def singular_product_roots(m, expr, x, got):
    if (
        type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(got, (list, tuple))
        or not expr.is_Mul
    ):
        return None
    if expr == x * m.log(-x):
        # Principal log vanishes only at -x=1; x=0 is outside its domain.
        expected = (-m.S.One,)
    elif expr == x * m.log(m.zoo * x):
        # Nonzero finite x sends the argument to zoo; zero makes it NaN.
        expected = ()
    elif expr == x / (m.fresnels(m.Rational(2, 3)) * m.asec(-7 * x)):
        # The Fresnel integral is strictly positive (its sine integrand
        # is positive on (0, 2/3]). The only numerator zero is excluded
        # by the reciprocal argument of asec.
        expected = ()
    elif expr in (x * x**m.I, x * x ** (-m.I)):
        # exp(±i Log(x)) cannot vanish at finite x != 0.
        expected = ()
    elif expr.has(m.log):
        params = expr.free_symbols - {x}
        if not params:
            if expr not in (x * m.log(x), x * m.log(m.sqrt(x))):
                return None
        elif len(params) == 1:
            (p,) = params
            if type(p) is not m.Symbol or p._assumptions_orig != {"positive": True}:
                return None
            if not any(expr == (x * m.log(m.sqrt(x)) / p**2) ** n for n in (2, 4)):
                return None
        else:
            return None
        # Principal Log(w) = 0 iff w = 1, and sqrt(x) = 1 iff x = 1.
        expected = (m.S.One,)
    else:
        return None
    # These are pointwise equations: neither Log(0) nor 0**(±i) is defined.
    if m.S.Zero in got:
        return bad("zero-is-outside-elementary-product-domain", root=0)
    return good() if tuple(got) == expected else None


def reciprocal_square_root_roots(m, expr, x, got):
    """Complete finite roots of a nonzero multiple of 5*p*x + 1/sqrt(x)."""
    if (
        type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(got, (list, tuple))
    ):
        return None
    params = expr.free_symbols - {x}
    if len(params) != 1:
        return None
    (p,) = params
    if type(p) is not m.Symbol or p._assumptions_orig != {"positive": True}:
        return None
    scale, _ = expr.as_coeff_Mul()
    if expr.is_Add:
        constant = x ** (-m.S.Half)
        matches = [
            c
            for term in expr.args
            for c, tail in [term.as_coeff_Mul()]
            if tail == constant
        ]
        if len(matches) != 1:
            return None
        (scale,) = matches
    if not scale.is_Rational or not scale or len(got) != 2:
        return None
    body = 5 * p * x + x ** (-m.S.Half)
    if expr not in (scale * body, m.Add(*(scale * term for term in body.args))):
        return None
    # Set w=sqrt(x) and exclude the pole x=0. Then w³=-1/(5p).
    # Principal sqrt accepts the two w at angles ±pi/3, not the
    # negative real w. Their squares are distinct and exhaust the roots.
    r = 5 ** (-m.S.One / 3) * p ** (-m.S.One / 3)
    plus, minus = ((r / 2 + sign * m.I * m.sqrt(3) * r / 2) ** 2 for sign in (1, -1))
    upper = (
        m.S.NegativeOne ** (2 * m.S.One / 3)
        * 5 ** (-2 * m.S.One / 3)
        * p ** (-2 * m.S.One / 3)
    )
    # exp(i*pi/3) + sqrt(3)*exp(5*i*pi/6) = -1 + i*sqrt(3).
    lower = (
        -r * m.S.NegativeOne ** (m.S.One / 3) / 2
        - r * m.S.NegativeOne ** (5 * m.S.One / 6) * m.sqrt(3) / 2
    ) ** 2
    a, b = got
    if (a in (plus, upper) and b in (minus, lower)) or (
        b in (plus, upper) and a in (minus, lower)
    ):
        return good()
    return None


def reciprocal_acoth_roots(m, expr, x, kw, got):
    if kw.get("domain", m.S.Complexes) != m.S.Complexes or type(x) is not m.Symbol:
        return None
    if x._assumptions_orig or not expr.is_Add:
        return None
    params = expr.free_symbols - {x}
    if len(params) != 1:
        return None
    (z,) = params
    if type(z) is not m.Symbol or z._assumptions_orig:
        return None
    c = m.acoth(m.Rational(2, 3))
    for n in (3, 5):
        if expr != -m.Rational(1, 3) / (x + z) - c**n:
            continue
        # The principal acoth(2/3) has real part log(5)/2, hence
        # is finite and nonzero. The unique affine inverse cannot
        # coincide with the excluded pole -z for any finite z.
        roots = m.FiniteSet(-z - 1 / (3 * c**n))
        if got == roots or got == m.Complement(roots, m.FiniteSet(-z), evaluate=False):
            return {**good(), "scope": "complete-solution-set"}
    return None


def rational_parameter_cubic(m, expr, x, kw, got):
    if (
        kw.get("domain", m.S.Complexes) != m.S.Complexes
        or type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(got, m.FiniteSet)
        or not expr.is_Add
    ):
        return None
    params = expr.free_symbols - {x}
    if len(params) != 1:
        return None
    (q,) = params
    if type(q) is not m.Symbol or q._assumptions_orig != {"rational": True}:
        return None
    for n in (2, 4):
        if expr != x**3 + q**n:
            continue
        e = m.Rational(n, 3)
        r = q**e
        unit = m.I * m.sqrt(3) * r / 2
        signed = m.FiniteSet(-r, r / 2 + unit, r / 2 - unit)
        # For negative rational q, the principal power r equals |q|^e
        # times a cube root of unity. This rotates the entire set into
        # itself. At q=0 all three expressions coalesce to the sole root.
        scale = m.Abs(q) ** e
        phase = (-m.S.One) ** m.Rational(1, 3) * scale
        perpendicular = (-m.S.One) ** m.Rational(5, 6) * m.sqrt(3) * scale / 2
        unsigned = m.FiniteSet(
            phase, -phase / 2 + perpendicular, -phase / 2 - perpendicular
        )
        if got in (signed, unsigned):
            return {**good(), "scope": "complete-solution-set"}
    return None


def integer_parameter_binomial(m, expr, x, kw, got):
    if (
        kw.get("domain", m.S.Complexes) != m.S.Complexes
        or type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(got, m.FiniteSet)
    ):
        return None
    params = expr.free_symbols - {x}
    if len(params) != 1:
        return None
    (k,) = params
    if type(k) is not m.Symbol or k._assumptions_orig != {"integer": True}:
        return None

    def fourth(r):
        return m.FiniteSet(r, -r, m.I * r, -m.I * r)

    if any(expr == m.log(a) * (x**4 + m.sqrt(k)) for a in (m.S(2), m.Rational(9, 5))):
        # The log is nonzero. Both radii below have fourth power -sqrt(k)
        # on either sign of k (and coalesce to zero at k=0).
        r = (m.S.One + m.I) * m.sqrt(2) * k ** m.Rational(1, 8) / 2
        # Construct the expanded rotations explicitly without using a CAS
        # expansion as an adjudicator.
        a = m.sqrt(2) * k ** m.Rational(1, 8) / 2
        expanded = m.FiniteSet(a + m.I * a, a - m.I * a, -a + m.I * a, -a - m.I * a)
        nested = fourth((-m.sqrt(k)) ** m.Rational(1, 4))
        if got in (expanded, fourth(r), nested):
            return {**good(), "scope": "complete-solution-set"}
    for n in (3, 4):
        if expr != (k + m.E) * x**n - 7:
            continue
        e = m.Rational(1, n)
        # E lies strictly between 2 and 3, so k+E cannot vanish. Each
        # displayed radius raised to n is exactly 7/(k+E), regardless
        # of the choice of nth root across the negative real axis.
        for r in (7**e * (k + m.E) ** (-e), 7**e * (1 / (k + m.E)) ** e):
            imag = m.I * m.sqrt(3) * r / 2
            roots = (
                fourth(r) if n == 4 else m.FiniteSet(r, -r / 2 + imag, -r / 2 - imag)
            )
            if got == roots:
                return {**good(), "scope": "complete-solution-set"}
    return None


def real_offset_quartic(m, expr, x, got):
    """Compare the four fourth-root phases without choosing a sign for the offset."""
    if (
        type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(got, (list, tuple))
    ):
        return None
    params = expr.free_symbols - {x}
    if len(params) != 2 or any(type(s) is not m.Symbol for s in params):
        return None
    r = next((s for s in params if s._assumptions_orig == {"real": True}), None)
    if r is None:
        return None
    (p,) = params - {r}
    if p._assumptions_orig != {"positive": True}:
        return None
    offset = r + m.sin(p) + m.Rational(7, 3)
    if expr != x**4 + offset:
        return None
    root = (-offset) ** m.Rational(1, 4)
    phase_scale = (
        m.sqrt(2)
        * 3 ** m.Rational(3, 4)
        * (3 * r + 3 * m.sin(p) + 7) ** m.Rational(1, 4)
        / 6
    )
    # The converted radius has fourth power offset/4, and
    # (±1±I)**4=-4. Both four-element orbits exhaust the roots,
    # including coalescence at zero when the offset vanishes.
    expanded = {
        a * phase_scale + b * m.I * phase_scale for a in (-1, 1) for b in (-1, 1)
    }
    if set(got) in (expanded, {root, -root, m.I * root, -m.I * root}):
        return good()
    return None


def reciprocal_parameter_binomial(m, expr, x, kw, got):
    if kw.get("domain", m.S.Complexes) != m.S.Complexes or type(x) is not m.Symbol:
        return None
    params = expr.free_symbols - {x}
    if x._assumptions_orig or len(params) != 1:
        return None
    (z,) = params
    if type(z) is not m.Symbol or z._assumptions_orig:
        return None
    for n in (6, 9):
        offset = expr - x ** (-n)
        shift = offset - z
        if not shift.is_Integer or expr != z + shift + x ** (-n):
            continue
        if got.func == m.Complement:
            witness = got.subs(z, -shift)
            if isinstance(witness, m.FiniteSet) and witness:
                return bad(
                    "reciprocal-binomial-zero-offset",
                    parameters={str(z): -int(shift)},
                    expected="EmptySet",
                    returned=repr(witness),
                )
            return None
        # For offset != 0, multiplying the original equation by x**n
        # gives x**n = -1/offset, which itself excludes zero. Enumerate
        # all n distinct phases explicitly; each multiplier has nth power -1.
        r = offset ** m.Rational(-1, n)
        roots = m.FiniteSet(
            *(
                r * m.cos(m.pi * m.Rational(2 * j + 1, n))
                + m.I * r * m.sin(m.pi * m.Rational(2 * j + 1, n))
                for j in range(n)
            )
        )
        base = m.Complement(roots, m.FiniteSet(0), evaluate=False)
        if got == m.ConditionSet(x, m.Ne(offset, 0), base):
            return {**good(), "scope": "complete-solution-set"}
    return None


def dyadic_binomial(m, expr, x, kw, got):
    """Compare exact phases for a monic binomial with stored dyadics."""
    from just.fuzzing._wigner_certificates import dyadic

    if (
        kw.get("domain", m.S.Complexes) != m.S.Complexes
        or type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(got, m.FiniteSet)
        or not expr.has(m.Float)
    ):
        return None
    # Only allow positive powers in the returned roots; exactification
    # must not cancel a denominator and silently lose a parameter pole.
    if any(p.exp.is_Rational is not True or p.exp <= 0 for p in got.atoms(m.Pow)):
        return None
    floats = expr.atoms(m.Float) | got.atoms(m.Float)
    if any(a._prec > 256 or abs(a._mpf_[2]) > 512 for a in floats):
        return None
    exact = {a: m.Rational(dyadic(a).numerator, dyadic(a).denominator) for a in floats}
    # Atoms are replaced simultaneously before comparing any coefficients.
    # No decimal formatting or tolerance is used for 1.0 and 0.5.
    original = expr.xreplace(exact)
    for n in (3, 4):
        offset = original - x**n
        if offset.has(x) or not offset.free_symbols:
            continue
        for term in m.Add.make_args(offset):
            coeff, tail = term.as_coeff_Mul()
            if not coeff.is_Rational or (
                tail != 1
                and any(
                    type(a) is not m.Symbol or a.is_commutative is not True
                    for a in m.Mul.make_args(tail)
                )
            ):
                return None
        r = (-offset) ** m.Rational(1, n)
        if n == 3:
            p = m.sqrt(3) * m.I * r / 2
            roots = m.FiniteSet(r, -r / 2 + p, -r / 2 - p)
        else:
            roots = m.FiniteSet(r, -r, m.I * r, -m.I * r)
        # The listed factors exhaust the nth roots of unity. If the
        # offset vanishes, the entire orbit coalesces to the single zero.
        if got.xreplace(exact) == roots:
            return {**good(), "scope": "complete-solution-set"}
    return None


def bessel_reciprocal_binomial(m, expr, x, kw, got):
    """Certify the degree-ten reciprocal Bessel binomial on its domain."""
    if (
        kw.get("domain", m.S.Complexes) != m.S.Complexes
        or type(x) is not m.Symbol
        or x._assumptions_orig
    ):
        return None
    k = m.Symbol("k", integer=True)
    p = m.Symbol("p", positive=True)
    w = m.Symbol("w", nonzero=True)
    a = expr - x ** (-10)
    if a not in (m.besseli(k, p / w), m.besseli(1 / k, p / w)):
        return None
    # For a positive argument and integer order, use I_{-n}=I_n
    # and the strictly positive power series. For reciprocal order,
    # k=0 is outside the domain, k=-1 reduces to integer order, and
    # every other 1/k is > -1, so its series also has positive terms.
    # Negative arguments multiply by a nonzero principal phase.
    # Thus a never vanishes on the source domain, and x**10=-1/a
    # gives exactly ten nonzero roots. A change in the chosen tenth
    # root only rotates the complete orbit.
    if got.func == m.ConditionSet:
        bound, guard, base = got.args
        if bound != x or guard != m.Ne(a, 0, evaluate=False):
            return None
        got = base
    points = []
    for piece in m.Union.make_args(got):
        if piece.func == m.Complement:
            piece, excluded = piece.args
            if excluded != m.FiniteSet(0):
                return None
        if piece.func != m.FiniteSet or len(points) + len(piece.args) > 10:
            return None
        points.extend(piece.args)
    if len(points) != 10:
        return None
    q = m.Rational(1, 10)
    u = m.Dummy("radius")
    for radius, parity in ((a ** (-q), 1), ((-1 / a) ** q, 0)):
        terms = [v.xreplace({radius: u}) for v in points]
        if any(v.free_symbols != {u} or v.has(m.Float) for v in terms):
            continue
        roots = {
            m.expand_mul(
                u * m.cos(m.pi * (2 * j + parity) * q)
                + m.I * u * m.sin(m.pi * (2 * j + parity) * q)
            )
            for j in range(10)
        }
        if {m.expand_mul(v) for v in terms} == roots:
            return {**good(), "scope": "complete-solution-set"}
    return None


def degree_hundred_binomial(m, expr, x, kw, got):
    if (
        kw.get("domain", m.S.Complexes) != m.S.Complexes
        or type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(got, m.FiniteSet)
        or len(got.args) != 100
    ):
        return None
    y, z = m.symbols("y z")
    p = m.Symbol("p", positive=True)
    shift = m.Pow(-1, z)
    for n in (1, 2):
        a = shift + p * y + 1 / y - n
        if expr == x**100 + a:
            break
    else:
        return None
    q = m.Rational(1, 100)
    numerator = shift * y + p * y**2 - n * y + 1
    u = m.Dummy("radius")
    # On y!=0, either carrier raised to the 100th power gives
    # the radicand indicated by its parity. The full phase orbit
    # therefore accounts for every root, including coalescence at a=0.
    for factors, parity in (((y ** (-q), numerator**q), 1), (((-a) ** q,), 0)):
        phases = set()
        for point in got.args:
            pieces = []
            for term in m.Add.make_args(point):
                tail = list(m.Mul.make_args(term))
                if any(f not in tail for f in factors):
                    break
                for f in factors:
                    tail.remove(f)
                if any(f.free_symbols or f.has(m.Float) for f in tail):
                    break
                pieces.append(m.Mul(*tail))
            else:
                phases.add(m.Add(*pieces))
                continue
            break
        else:
            expected = {
                m.cos(m.pi * (2 * j + parity) * q)
                + m.I * m.sin(m.pi * (2 * j + parity) * q)
                for j in range(100)
            }
            if {m.expand_mul(u * v) for v in phases} == {
                m.expand_mul(u * v) for v in expected
            }:
                return {**good(), "scope": "complete-solution-set"}
    return None


def eta_cubic_rounding(m, expr, x, got):
    """Certify coefficientwise backward error, not uniform forward error."""
    from fractions import Fraction as Q

    from just.fuzzing._wigner_certificates import dyadic

    c = m.Symbol("c", complex=True, finite=True)
    if (
        not isinstance(got, (list, tuple))
        or len(got) != 3
        or any(not isinstance(v, m.Expr) for v in got)
        or type(x) is not m.Symbol
        or x._assumptions_orig
        or expr != (x**3 + c + m.Float("1.0") - m.Rational(31, 30240) * m.pi**6)
    ):
        return None
    radicals = set().union(*(v.atoms(m.Pow) for v in got))
    if len(radicals) != 1:
        return None
    (radius,) = radicals
    if radius.exp != m.Rational(1, 3):
        return None

    def q(v):
        if type(v) is m.Float and v._prec == 53 and abs(v._mpf_[2]) <= 128:
            return dyadic(v)
        if v.is_Rational:
            return Q(int(v.p), int(v.q))
        raise ValueError("not an exact dyadic coefficient")

    try:
        affine, constant = radius.base.as_independent(c, as_Add=True)
        a = q(constant.coeff(c))
        if constant != constant.coeff(c) * c:
            return None
        b = q(affine)
        if a not in (-1, 30240):
            return None
        phases = set()
        cubes = []
        u = m.Dummy("radius", real=True)
        for value in got:
            normalized = m.expand_mul(value.xreplace({radius: u}))
            scale = normalized.coeff(u)
            if normalized != m.expand_mul(scale * u):
                return None
            real, imag = map(q, scale.as_real_imag())
            sign = -1 if a > 0 else 1
            if imag == 0 and sign * real > 0:
                phases.add(0)
            elif imag and sign * real < 0:
                phases.add(1 if imag > 0 else -1)
            else:
                return None
            cubes.append(
                (real * (real**2 - 3 * imag**2), imag * (3 * real**2 - imag**2))
            )
    except (ValueError, TypeError, AttributeError):
        return None
    if len(phases) != 3:
        return None
    try:
        from flint import arb, fmpq
        from just.referee._referee import precision
    except ImportError:
        return None

    def ball(v):
        return arb(fmpq(v.numerator, v.denominator))

    with precision(192):
        target = 1 - 31 * arb.pi() ** 6 / 30240
        tol = arb(2) ** -46
        # Each root cubed has coefficients a*cube and b*cube. Bound
        # real and imaginary errors separately; the three phases
        # occupy distinct sectors, so duplicated candidates cannot pass.
        if all(
            abs(ball(a * re + 1)) + abs(ball(a * im)) < tol
            and abs(ball(b * re) + target) + abs(ball(b * im)) < tol
            for re, im in cubes
        ):
            return {**good(), "scope": "rounded-cubic-backward-error"}
    return None


def closed_cosine_quartic(m, expr, x, kw, got):
    """Match all four numerical candidates to distinct certified roots."""
    if (
        kw.get("domain", m.S.Complexes) != m.S.Complexes
        or type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(got, m.FiniteSet)
        or len(got.args) != 4
    ):
        return None
    for shift in (10, 15):
        if expr == m.cos(m.sqrt(m.I)) + m.Float(shift) - x**4:
            break
    else:
        return None
    if any(root.free_symbols for root in got.args):
        return None
    try:
        from flint import acb, arb
        from just.referee._referee import Evaluator, Uncertified, precision
    except ImportError:
        return None
    with precision(192):
        t = 1 / arb(2).sqrt()
        # Evaluate the input independently, not via the producer's
        # decomposition. A nonzero radicand has four distinct phases.
        radius = (shift + acb(t, t).cos()).root(4)
        roots = [radius, -radius, acb(0, 1) * radius, -acb(0, 1) * radius]
        bound = abs(radius) * arb(2) ** -46
        matched = set()
        ev = Evaluator({}, False)
        try:
            for candidate in got.args:
                value = ev(candidate)
                near = [j for j, root in enumerate(roots) if abs(value - root) < bound]
                if len(near) != 1 or near[0] in matched:
                    return None
                matched.add(near[0])
        except (Uncertified, ValueError, TypeError, ArithmeticError):
            return None
        if len(matched) == 4:
            return {**good(), "scope": "rounded-closed-quartic"}
    return None


def vanishing_product_coefficient(m, expr, x, kw, got):
    """Check the zero-multiplier fiber of the historical quartic product."""
    from just.fuzzing._fuzz_gen import build

    if kw.get("domain", m.S.Complexes) != m.S.Complexes:
        return None
    k, o, p, r, y = (build(["sym", name], m) for name in "kopry")
    sample = None
    witness = None
    for shift in (1, 2):
        if expr == (r * y**2 + shift - m.E) * (x**4 - 1):
            sample = {r: m.E - shift, y: m.S.One}
            witness = {"r": f"E-{shift}", "y": 1}
            break
    if sample is None:
        coefficient = m.exp(r) * m.E * p * (r * y**2 + m.S.Half - m.E)
        if not any(
            expr
            == coefficient
            * ((k**power) ** (6 * o) - x**4)
            * (n**2 + m.sin(m.EulerGamma))
            for power in (1, 3)
            for n in (4, 6)
        ):
            return None
        sample = {k: m.S.One, o: m.S.One, p: m.S.One, y: m.S.One, r: m.E - m.S.Half}
        witness = {"k": 1, "o": 1, "p": 1, "y": 1, "r": "E-1/2"}
    expected = m.ConditionSet(x, m.Eq(expr, 0, evaluate=False), m.S.Complexes)
    if got == expected or (got.func == m.ConditionSet and got.dummy_eq(expected)):
        return {**good(), "scope": "complete-solution-set"}
    if isinstance(got, m.FiniteSet) and got.xreplace(sample).contains(0) is m.false:
        # Every factor is finite at the witness; the multiplier is zero.
        return bad("solveset-loses-zero-multiplier", missing=0, **witness)
    return None


def reciprocal_tanh_strip(m, expr, x, got):
    """Check the eight principal representatives of the reciprocal tanh zero."""
    if not isinstance(got, (tuple, list)) or len(got) != 8:
        return None
    from just.fuzzing._fuzz_gen import build

    k = build(["sym", "k"], m)
    if expr != 1 / m.tanh(4 * k * x):
        return None
    # coth(4*k*x) = (exp(8*k*x)+1)/(exp(8*k*x)-1).
    # Its zeros in -pi < Im(k*x) <= pi are the eight odd eighths
    # of i*pi. The original family has no zeros on the k=0 fiber.
    angles = range(-7, 8, 2)
    values = {m.I * m.pi * m.Rational(n, 8) / k: n for n in angles}
    # b + i*a = exp(i*pi/8) by the positive half-angle formulas.
    # Rotating it by pi/4 yields (b-a)/sqrt(2)+i*(b+a)/sqrt(2).
    h = m.sqrt(2) / 2
    a, b = m.sqrt((1 - h) / 2), m.sqrt((1 + h) / 2)
    real, imag = h * b - h * a, h * b + h * a
    for n, re, im in (
        (3, real, imag),
        (-1, imag, -real),
        (7, -imag, real),
        (-5, -real, -imag),
    ):
        phase = m.Add(*m.Add.make_args(re), *(m.I * q for q in m.Add.make_args(im)))
        values[m.log(phase) / k] = n
    if {values.get(root) for root in got} == set(angles):
        return {**good(), "scope": "reciprocal-tanh-principal-strip-nonzero-parameter"}
    return None


def integer_seventh_root_fiber(m, expr, x, got):
    """Certify the finite root set of x - k**8*x**8 for integer k."""
    if not isinstance(got, (tuple, list)) or len(got) != 8:
        return None
    from just.fuzzing._fuzz_gen import build

    k = build(["sym", "k"], m)
    if expr != x - k**8 * x**8:
        return None
    # Besides x=0, x**7=1/k**8. For negative k the principal
    # k**(-8/7) differs from Abs(k)**(-8/7) by exp(-8*pi*i/7),
    # which only permutes all seven phases. At k=0 only x=0
    # survives; the seven expressions with negative powers have poles.
    for base in (k, m.Abs(k)):
        radius = base ** m.Rational(-8, 7)
        expected = {m.S.Zero}
        for j in range(-3, 4):
            theta = m.Rational(2 * j, 7) * m.pi
            expected.add(radius * m.cos(theta) + m.I * radius * m.sin(theta))
        if set(got) == expected:
            return {**good(), "scope": "finite-solutions-integer-seventh-root-fibers"}
    return None


def beta_power_zero_candidate(m, expr, x, got):
    """Reject a base-only root on a fiber where the beta exponent vanishes."""
    if not isinstance(got, (tuple, list)):
        return None
    from just.fuzzing._fuzz_gen import build

    w, y = (build(["sym", name], m) for name in "wy")
    exponent = m.beta(x, w) ** m.Rational(1, 3)
    for degree in (3, 4, 5):
        if expr != (x**degree + 2 * y) ** exponent:
            continue
        h = m.Rational(1, degree)
        if degree == 5:
            # At x=1/2 and w=-3/2 the sum is -1, so beta is
            # zero again. The principal fifth root is positive here.
            if 2**h * (-y) ** h in got:
                return bad(
                    "solve-drops-vanishing-beta-exponent",
                    x="1/2",
                    w="-3/2",
                    y="-1/64",
                    residual=1,
                )
            continue
        if degree == 3:
            # y=1/16. For the second candidate, the principal
            # argument pi/3 adds to the phase 2*pi/3.
            candidates = (-(2**h) * y**h, 2**h * (-y) ** h * (-1 + m.sqrt(3) * m.I) / 2)
        else:
            # y=-1/32. The pi/4 argument of y**(1/4) adds
            # to the phase 3*pi/4 in the first candidate.
            candidates = (2 ** (3 * h) * y**h * (-1 + m.I) / 2, -(2**h) * (-y) ** h)
        if any(candidate in got for candidate in candidates):
            # Gamma(-1/2) is finite and Gamma(-1) has a pole, so
            # beta(-1/2, -1/2) = 0. This leaves 0**0 = 1.
            return bad(
                "solve-drops-vanishing-beta-exponent",
                x="-1/2",
                w="-1/2",
                y=str(-((-m.S.Half) ** degree) / 2),
                residual=1,
            )
    return None


def tangent_scale_plateau(m, expr, x, got):
    """A finite list misses the full plane on a zero-scale fiber."""
    from just.fuzzing._fuzz_gen import build

    if x != build(["sym", "x"], m) or not isinstance(got, (tuple, list)):
        return None
    k, r, j = (build(["sym", name], m) for name in "krm")
    if any(expr == m.tan((x**d + k) * (k + j / r)) for d in (3, 4)):
        # The denominator is one and the scale vanishes, so every
        # finite complex x is a root, regardless of the listed formulas.
        return bad(
            "tangent-scale-loses-full-plane",
            k=-1,
            r=1,
            m=1,
            returned_candidates=len(got),
            expected="Complexes",
        )
    return None


def cancellation_biquadratic(m, expr, x, got):
    """Refute roots separated from both scales of a biquadratic."""
    if not isinstance(got, (tuple, list)):
        return None
    from just.fuzzing._fuzz_gen import build

    k = build(["sym", "k"], m)
    eps = m.Float("1e-20")
    sign = next(
        (j for j in (-1, 1) if expr == x**4 + k * x**2 + m.tan(j) + m.I * eps), None
    )
    if sign is None:
        return None
    try:
        from flint import acb

        from just.referee._referee import Evaluator, Uncertified, precision
    except ImportError:
        return None
    with precision(256):
        at = 10**20
        ev = Evaluator({k: acb(at)})
        for i, candidate in enumerate(got):
            try:
                radius = abs(ev(candidate))
            except (Uncertified, ValueError, TypeError, ArithmeticError):
                continue
            if radius > 1 and radius < 100:
                # |k*x**2| > 10**20, while |x**4| < 10**8 and
                # |tan(±1) + i*eps| < 3. Taylor bounds give
                # cos(1)>1/2, hence |sin(1)/cos(1)|<2.
                return bad(
                    "biquadratic-cancellation-spurious-intermediate-root",
                    k=at,
                    candidate_index=i,
                    modulus_between=[1, 100],
                )
    from fractions import Fraction as Q

    from flint import arb, fmpq

    from just.fuzzing._wigner_certificates import dyadic

    # In this representation the two squared roots share the exact
    # dyadic slope inside and outside the discriminant. Their sum
    # and product therefore reconstruct a single coefficientwise
    # nearby polynomial, even when the two terms almost cancel.
    t = m.Float("1.0000000000000001e-5", precision=53)
    scale = m.Float("5000000000.0", precision=53)
    square = m.Float("2.5e19", precision=53)
    offset = m.Float("1.5574077246549023e20", precision=53)
    inner = (square * k**2 - sign * offset - m.I) ** m.Float("0.5", precision=53)
    expected = {
        phase * t * m.I * m.sqrt(scale * k + branch * inner)
        for phase in (-1, 1)
        for branch in (-1, 1)
    }
    if len(got) == 4 and set(got) == expected:
        a = dyadic(t) ** 2
        b = dyadic(scale)
        if dyadic(square) != b * b:
            return None
        tol = Q(1, 2**45)
        if abs(2 * a * b - 1) >= tol or abs(a * a / dyadic(eps) - 1) >= tol:
            return None
        real = a * a * dyadic(offset)
        with precision(128):
            target = arb(1).tan()
            actual = arb(fmpq(real.numerator, real.denominator))
            if abs(actual - target) < target * arb(2) ** -45:
                # The imaginary part of the discriminant is nonzero
                # for every finite integer k; so are both squared roots.
                return {**good(), "scope": "biquadratic-coefficient-backward-error"}
    return None


def log_scaled_binomial(m, expr, x, got):
    """Check the zero-scale specialization without numerically raising r**a."""
    if (
        type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(expr, m.Expr)
        or not isinstance(got, (list, tuple))
    ):
        return None
    scale, dependent = expr.as_independent(x, as_Add=False)
    if dependent.func is not m.Add or len(dependent.args) != 2:
        return None
    powers = [
        term
        for term in dependent.args
        if term.func is m.Pow
        and term.base == x
        and term.exp.is_Integer
        and term.exp > 1
    ]
    if len(powers) != 1:
        return None
    (linear,) = (term for term in dependent.args if term != powers[0])
    z, variable = linear.as_independent(x, as_Add=False)
    if variable != x or type(z) is not m.Symbol or z._assumptions_orig:
        return None
    terms = m.Mul.make_args(scale)
    sums = [term for term in terms if term.func is m.Add]
    if len(sums) != 1 or len(sums[0].args) != 3 or len(terms) > 2:
        return None
    (total,) = sums
    offsets = [term for term in total.args if term.is_Rational or term.is_Float]
    logs = [term for term in total.args if term.func is m.log and len(term.args) == 1]
    integers = [
        term
        for term in total.args
        if type(term) is m.Symbol and term._assumptions_orig == {"integer": True}
    ]
    if len(offsets) != 1 or len(logs) != 1 or len(integers) != 1:
        return None
    (r,) = logs[0].args
    (k,) = integers
    if type(r) is not m.Symbol or r._assumptions_orig != {"real": True}:
        return None
    for term in terms:
        if term == total:
            continue
        if (
            term.func is not m.Pow
            or term.base != r
            or not (term.exp.is_Rational or term.exp.is_Float)
        ):
            return None
    # The replay offset is an exact dyadic; cap this conversion to a small
    # value rather than rationalizing arbitrary floating exponents.
    offset = offsets[0]
    half = m.Float("0.5", precision=offset._prec) if offset.is_Float else m.S.Half
    if offset != half:
        return None
    # r = exp(-1/2) is strictly positive. Any real power factor is finite
    # there and k + log(r) + 1/2 is exactly zero. At z=0 every returned
    # historical candidate is zero, even if its phase is rounded.
    if any(not (m.sympify(root).xreplace({z: m.S.Zero})).is_zero for root in got):
        return None
    return bad(
        "logarithmic-binomial-omits-zero-scale-fiber",
        at=1,
        parameters={str(r): "exp(-1/2)", str(k): 0, str(z): 0},
    )


def real_scale_polygamma(m, expr, x, got):
    """A real scale can vanish with all other factors defined."""
    if (
        type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(got, (list, tuple))
    ):
        return None
    from just.fuzzing._fuzz_gen import build

    r, k, y, p, j = (build(["sym", name], m) for name in "rkypm")
    constant = (
        k**r + p * y + m.sqrt(r) + (k + r) ** 2 + m.polygamma(r, y) - m.Rational(1, 10)
    )
    parameters = {"r": 0, "k": 1, "y": 1, "p": 1, "m": 1}
    assignments = {r: 0, k: 1, y: 1, p: 1, j: 1}
    witness, bound = 2, 1
    if not any(
        expr == r * x * (x**degree + j ** (-m.S.Half) - m.Float("0.1")) * constant
        for degree in (3, 4)
    ):
        a = m.Symbol("a")
        if not any(
            expr == a * r * x * (x**4 + scale / m.sqrt(j) - m.Float("0.1"))
            for scale in (1, 10**20)
        ):
            return None
        parameters = {"r": 0, "a": 1, "m": 1}
        assignments = {r: 0, a: 1, j: 1}
        witness = bound = 10**6
    # At these assignments the independent factors are finite and r=0.
    # Bound the stored candidates themselves, not recomputed roots.
    try:
        from flint import acb
        from just.referee._referee import Evaluator, Uncertified, precision
    except ImportError:
        return None
    with precision(192):
        ev = Evaluator({symbol: acb(value) for symbol, value in assignments.items()})
        try:
            if not all(abs(ev(m.sympify(root))) < bound for root in got):
                return None
        except (Uncertified, ValueError, TypeError, ArithmeticError):
            return None
    return bad(
        "polygamma-product-omits-zero-scale-fiber",
        at=witness,
        parameters=parameters,
    )


def nested_sinh_exp_roots(m, expr, x, got):
    """Refute a list confined to the principal inner-log branch."""
    if (
        type(x) is not m.Symbol
        or x._assumptions_orig
        or expr.func is not m.sinh
        or not isinstance(got, (list, tuple))
    ):
        return None
    from just.fuzzing._fuzz_gen import build

    n = build(["sym", "n"], m)
    (arg,) = expr.args
    coefficient = arg.coeff(m.exp(x))
    if not (coefficient.is_Rational or coefficient.is_Float) or not 0 < coefficient < 5:
        return None
    if arg != coefficient * m.exp(x) + m.acos(-n):
        return None
    try:
        from just.referee._referee import Evaluator, Uncertified, precision
    except ImportError:
        return None
    with precision(192):
        ev = Evaluator({})
        for candidate in got:
            if candidate.func is not m.log or len(candidate.args) != 1:
                return None
            (inner,) = candidate.args
            if inner.func is not m.log or len(inner.args) != 1:
                return None
            try:
                modulus = abs(ev(inner.args[0].xreplace({n: -m.S.One})))
            except (Uncertified, ValueError, TypeError, ArithmeticError):
                return None
            if not (modulus > 1 / 2 and modulus < 2):
                return None
    # At n=-1 the offset is zero. Every finite candidate has exp(x)=Log(u)
    # with |Log(u)| < sqrt(log(2)**2 + pi**2) < 4. This bound also excludes
    # any 2*pi*I translates of those candidates, not just the principal x.
    # At the witness exp(x)=10*pi*I/a, whose modulus is >6 since 0<a<5.
    return bad(
        "nested-sinh-exponential-omits-inner-branches",
        at="log(10*pi*I/a)",
        n=-1,
        candidate_exp_modulus_upper_bound=4,
    )


def bessel_zero_scale_roots(m, expr, x, got):
    """Certify a zero leading coefficient and zero Bessel offset on one fiber."""
    if (
        type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(got, (list, tuple))
    ):
        return None
    r, y = m.Symbol("r", real=True), m.Symbol("y")
    offset = expr - r**4 * x**8
    if offset.func is not m.besseli or len(offset.args) != 2:
        return None
    order, arg = offset.args
    scale = next((s for s in (1, 3) if arg in (s / y, m.Float(s) / y)), None)
    if scale is None:
        return None
    order_pair = next(
        (
            (n, d)
            for n, d in ((9, 16), (25, 16), (27, 64))
            if order in (m.Rational(n, d), m.Float(n / d))
        ),
        None,
    )
    if order_pair is None:
        return None
    n, d = order_pair
    t = m.Dummy("common_radical")
    exponent = m.Rational(1, 8)
    for candidate in got:
        atoms = candidate.atoms(m.besseli)
        if len(atoms) != 1:
            return None
        (atom,) = atoms
        if atom.args[0] not in (m.Rational(n, d), m.Float(n / d)) or atom.args[
            1
        ] not in (scale / y, m.Float(scale) / y):
            return None
        # Both reported representations have a negative power of r, outside
        # or inside the radical. Verify the entire candidate has that form.
        for radical in (atom**exponent, (-atom / r**4) ** exponent):
            collapsed = m.expand_mul(candidate.xreplace({radical: t}))
            base = t / m.sqrt(r) if radical == atom**exponent else t
            c = m.Add(*(term / base for term in m.Add.make_args(collapsed)))
            if (
                c.is_number
                and c.is_finite is True
                and c.is_zero is False
                and m.expand_mul(c * base) == collapsed
            ):
                break
        else:
            return None
    try:
        from flint import arb
        from just.referee._referee import precision
    except ImportError:
        return None
    with precision(128):
        nu = arb(n) / d
        if not (arb(1).bessel_j(nu) > 0 and arb(6).bessel_j(nu) < 0):
            return None
    # Continuity gives t0 in (1, 6) with J_nu(t0)=0; continuation on
    # the principal branch gives I_nu(i*t0)=exp(i*pi*nu/2)*J_nu(t0).
    # At r=0 and y=-scale*i/t0 the source is identically zero, while none of
    # the divided formulas supplies x=1 on that fiber.
    return bad(
        "bessel-binomial-omits-zero-scale-fiber",
        at=1,
        r=0,
        y="-I/t0" if scale == 1 else "-3*I/t0",
        bessel_j_zero_interval=[1, 6],
    )


def affine_log_zero_scale(m, expr, x, got):
    """Check the defined logarithmic equation on the zero-slope fiber."""
    if (
        type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(got, (list, tuple))
    ):
        return None
    r, y = m.symbols("r y")
    if expr != x * (y + r + m.S.Half) + m.log(x - m.S.Half):
        return None
    at = {r: m.S.Zero, y: -m.S.Half}
    # The source is log(x-1/2), so 3/2 is a zero. Only refute lists
    # whose every entry is explicitly undefined after exact substitution.
    if all(m.sympify(root).xreplace(at) is m.nan for root in got):
        return bad("affine-log-omits-zero-slope-root", r=0, y="-1/2", at="3/2")
    return None


def principal_three_halves_candidate_orbit(m, expr, x, got):
    """Compare solve's candidate lists, not the principal-power solution set."""
    if (
        type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(got, (list, tuple))
        or len(got) != 3
    ):
        return None
    y, p = m.symbols("y p")
    for exponent in (2, 4):
        constant = m.pi**exponent * m.cosh(m.Integer(2**64 + 1))
        a = p + constant - 12 / y
        if expr == x ** m.Rational(3, 2) - a:
            break
    else:
        return None
    third = m.Rational(1, 3)
    radicand = p * y + constant * y - 12
    for scale, first in (
        (a**third, a ** (2 * third)),
        (y ** (-third) * radicand**third, y ** (-2 * third) * radicand ** (2 * third)),
    ):
        phases = [
            (-scale / 2 + sign * m.I * m.sqrt(3) * scale / 2) ** 2 for sign in (-1, 1)
        ]
        if set(got) == {first, *phases}:
            # Both scales cube to a on y != 0. If a != 0 they differ
            # by a cube root of unity, which permutes the squared orbit.
            # At a == 0 both orbits collapse to {0}. This does not
            # validate each candidate against the original branch of x**(3/2).
            return {**good(), "scope": "same-cubic-candidate-orbit"}
    return None
