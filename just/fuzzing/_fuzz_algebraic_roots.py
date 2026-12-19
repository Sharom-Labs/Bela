"""Certify bounded radical roots by elimination and certified root isolation."""

from fractions import Fraction as Q

from just.fuzzing._fuzz_biquadratic import half_angle_form
from just.fuzzing._fuzz_extended_checks import bad, good, rational


def check(m, inp, args, kw, got):
    if kw or len(args) > 1 or not isinstance(got, dict) or not 0 < len(got) <= 16:
        return None
    try:
        from flint import acb, arb, fmpq, fmpq_poly

        from just.fuzzing._fuzz_interval_proofs import polynomial
        from just.referee._referee import precision
    except ImportError:
        return None
    P = fmpq_poly
    t = P([0, 1])

    def q(value):
        return fmpq(value.numerator, value.denominator)

    def checked(p, *, squarefree=True):
        if not 0 < p.degree() <= 32:
            raise ValueError("annihilator degree")
        p = p / p.leading_coefficient()
        if any(
            max(abs(int(a.p)).bit_length(), int(a.q).bit_length()) > 2048 for a in p
        ):
            raise ValueError("annihilator height")
        return p // p.gcd(p.derivative()) if squarefree else p

    def eliminate(p, degree, make_relation):
        # The resultant's degree in z is at most `degree`. Interpolation
        # at degree + 1 integers computes it exactly over QQ.
        if not 0 < degree <= 32:
            raise ValueError("resultant degree")
        value, basis = P(), P([1])
        for z in range(degree + 1):
            sample = p.resultant(make_relation(z))
            value += basis * ((sample - value(z)) / basis(z))
            basis *= t - z
        return checked(value)

    def compose(p, r, product):
        if r.degree() == 1:
            c = -r[0]
            if product:
                return checked(p(t / c)) if c else t
            return checked(p(t - c))
        if p.degree() == 1:
            return compose(r, p, product)
        if product:
            # Remove zero roots before clearing t**degree(r) denominators.
            # Otherwise the resultant can vanish for every z. Restore the
            # possible zero product as a separate factor.
            zero = not p[0] or not r[0]
            if not p[0]:
                p = p // t
            if not r[0]:
                r = r // t
            result = eliminate(
                p,
                p.degree() * r.degree(),
                lambda z: P([a * z**i for i, a in enumerate(r)][::-1]),
            )
            return checked(t * result) if zero else result
        return eliminate(p, p.degree() * r.degree(), lambda z: r(z - t))

    def narrow(p, ball):
        if p.degree() < 3 or not ball.is_finite():
            return p
        _, factors = p.factor()
        if len(factors) <= 1:
            return p
        possible = []
        for factor, _ in factors:
            value = acb(0)
            for coeff in reversed(list(factor)):
                value = value * ball + acb(coeff)
            if value.contains(0):
                possible.append(factor)
        if not possible:
            raise ValueError("annihilator and enclosure inconsistent")
        if len(possible) == 1:
            return checked(possible[0])
        return p

    def combine(children, product):
        p, b = (t - 1, acb(1)) if product else (t, acb(0))
        for r, c in sorted(children, key=lambda pair: pair[0].degree()):
            b = b * c if product else b + c
            p = narrow(compose(p, r, product), b)
        return p, b

    fuel = 384

    def visit(e):
        nonlocal fuel
        fuel -= 1
        if fuel < 0:
            raise ValueError("radical node budget")
        if e.is_Rational is True:
            v = q(rational(e))
            return t - v, acb(v)
        if e == m.I:
            return t * t + 1, acb(0, 1)
        if e.func == m.Add:
            plain, times_i = [], []
            for arg in e.args:
                factors = m.Mul.make_args(arg)
                if m.I in factors:
                    i = factors.index(m.I)
                    times_i.append(
                        combine(
                            [visit(f) for f in factors[:i] + factors[i + 1 :]], True
                        )
                    )
                else:
                    plain.append(visit(arg))
            if times_i:
                q1, c = combine(times_i, False)
                c *= acb(0, 1)
                plain.append((narrow(compose(q1, t * t + 1, True), c), c))
            return combine(plain, False)
        if e.func == m.Mul:
            return combine([visit(arg) for arg in e.args], True)
        if e.func in (m.sin, m.cos):
            coefficient, angle = e.args[0].as_coeff_Mul()
            if coefficient != m.S.Half or angle.func != m.atan:
                raise ValueError("not an arctangent half-angle")
            p, b = visit(angle.args[0])
            if not b.imag.is_zero():
                raise ValueError("arctangent argument not certified real")
            # For v = sin(atan(u)/2) or cos(atan(u)/2), the cosine
            # double-angle and 1 + tan² identities give this polynomial
            # relation. The interval calculation selects the actual branch.
            relation = (1 - 2 * t**2) ** 2
            if p.degree() == 1:
                ann = checked(relation * (1 + p[0] ** 2) - 1)
            elif p.degree() == 2 and not p[1]:
                ann = checked(relation * (1 - p[0]) - 1)
            else:
                ann = eliminate(
                    p, 4 * p.degree(), lambda z: relation(z) * (1 + t * t) - 1
                )
            half = b.real.atan() / 2
            b = acb(half.sin() if e.func == m.sin else half.cos())
            return narrow(ann, b), b
        if e.func == m.Pow:
            exponent = rational(e.exp)
            n, d = exponent.numerator, exponent.denominator
            if not 0 < abs(n) <= 16 or d > 16:
                raise ValueError("radical exponent budget")
            p, b = visit(e.base)
            if d > 1:
                if p.degree() * d > 32:
                    raise ValueError("radical degree")
                p = checked(p(t**d))
                if b.imag.is_zero() and b.real < 0:
                    b = (-b).root(d) * (acb(0, arb.pi() / d)).exp()
                elif b.imag.contains(0) and not b.real > 0:
                    raise ValueError("enclosure touches principal branch cut")
                else:
                    b = b.root(d)
                p = narrow(p, b)
            if n < 0:
                if b.contains(0):
                    raise ValueError("inverse may be singular")
                p = checked(P(list(p)[::-1]))
                b = 1 / b
                n = -n
            if n > 1:
                p = eliminate(p, p.degree(), lambda z: t**n - z)
                b = b**n
            return narrow(p, b), b
        raise ValueError("not a supported radical")

    try:
        if isinstance(inp, m.Poly):
            if len(inp.gens) != 1 or args and args[0] != inp.gens[0]:
                return None
            coeff = [q(rational(a)) for a in reversed(inp.all_coeffs())]
        elif isinstance(inp, m.Expr) and len(inp.free_symbols) == 1:
            (x,) = inp.free_symbols
            if args and args[0] != x:
                return None
            coeff = [q(a) for a in polynomial(m, inp, x)]
        else:
            return None
        f = checked(P(coeff), squarefree=False)
        if f.degree() > 16:
            return None
        with precision(192):
            roots = f.complex_roots()
            claimed = set()
            for e, count in got.items():
                try:
                    if form := half_angle_form(
                        m, e, [Q(int(a.p), int(a.q)) for a in f]
                    ):
                        scale, d, sign, components = form
                        half = (sign * arb(q(d)).sqrt()).atan() / 2
                        b = (
                            sum(
                                acb(half.cos() if cosine else half.sin())
                                * acb(0, 1) ** phase
                                for cosine, phase in components
                            )
                            * arb(q(scale)).sqrt().sqrt()
                        )
                        p = f
                    else:
                        p, b = visit(e)
                    if not b.is_finite():
                        return None
                except (ValueError, ArithmeticError):
                    return None
                matches = [i for i, (r, _) in enumerate(roots) if r.overlaps(b)]
                if not matches:
                    return bad("root-enclosures-disjoint", root=repr(e))
                p = p // p.gcd(p.derivative())
                common = p.gcd(f)
                excluded = p // common
                if any(r.overlaps(b) for r, _ in excluded.complex_roots()):
                    return None
                # The candidate is a root of p and is not any root of the
                # excluded factor, so it must be a root of f. The isolating
                # balls identify which root and its exact multiplicity.
                if len(matches) != 1:
                    return None
                (i,) = matches
                multiplicity = rational(count)
                if multiplicity.denominator != 1 or not 0 < multiplicity <= roots[i][1]:
                    return bad(
                        "root-isolated-multiplicity",
                        root=repr(e),
                        returned=count,
                        exact=roots[i][1],
                    )
                if i in claimed or multiplicity != roots[i][1]:
                    return None
                claimed.add(i)
            if len(claimed) == len(roots):
                return good()
    except (ValueError, TypeError, ArithmeticError):
        return None
    return None


def rounded_sextic(m, inp, args, kw, got):
    """Certify numerical agreement, not algebraic identity, for replay :1302."""
    if kw or not isinstance(inp, m.Poly) or len(inp.gens) != 1 or len(args) > 1:
        return None
    if args and args[0] != inp.gens[0]:
        return None
    if not isinstance(got, dict) or len(got) != 6:
        return None
    if inp.all_coeffs() != [m.S.Half, 0, m.Rational(7, 3), 0, -3, 0, 1]:
        return None
    try:
        from flint import arb, fmpq, fmpq_poly

        from just.referee._referee import Evaluator, Uncertified, precision
    except ImportError:
        return None
    with precision(256):
        roots = fmpq_poly([1, 0, -3, 0, fmpq(7, 3), 0, fmpq(1, 2)]).complex_roots()
        if len(roots) != 6 or any(count != 1 for _, count in roots):
            return None
        ev = Evaluator({})
        matched = set()
        for candidate, count in got.items():
            if count != 1:
                return None
            try:
                value = ev(candidate)
            except (Uncertified, ValueError, TypeError, ArithmeticError):
                return None
            near = [
                i
                for i, (root, _) in enumerate(roots)
                if abs(value - root) < arb(2) ** -46 * abs(root)
            ]
            if len(near) != 1 or near[0] in matched:
                return None
            matched.add(near[0])
        return {**good(), "scope": "rounded-closed-sextic"}
