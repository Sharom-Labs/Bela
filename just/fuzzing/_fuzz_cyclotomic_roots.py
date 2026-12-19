"""Exact root comparison in Q[z]/(Phi_D) for bounded binomial root sets."""

from fractions import Fraction as Q
from functools import lru_cache
from math import lcm

from just.fuzzing import _fuzz_algebra_checks as alg
from just.fuzzing._fuzz_extended_checks import bad, good, rational


@lru_cache(maxsize=64)
def cyclotomic(degree):
    poly = (-Q(1),) + (Q(0),) * (degree - 1) + (Q(1),)
    for d in range(1, degree):
        if degree % d == 0:
            poly, remainder = alg.divmod_poly(poly, cyclotomic(d))
            assert remainder == alg.ZERO
    return poly


def field(m, order, *, radicals=False):
    def phase(angle):
        index = angle * order / 2
        if index.denominator != 1:
            raise ValueError("unsupported phase")
        return (Q(0),) * (int(index) % order) + (Q(1),)

    def product(a, b):
        out = [Q(0)] * order
        for i, c in enumerate(a):
            if c:
                for j, d in enumerate(b):
                    if d:
                        out[(i + j) % order] += c * d
        return alg.trim(out)

    def cosine(angle):
        return alg.scale(alg.add(phase(angle), phase(-angle)), Q(1, 2))

    def unit(expr, fuel):
        fuel[0] -= 1
        if fuel[0] < 0:
            raise ValueError("binomial root size budget")
        if expr.is_Rational:
            return (rational(expr),)
        if expr == m.I:
            return phase(Q(1, 2))
        if expr.is_Add:
            acc = alg.ZERO
            for term in expr.args:
                acc = alg.add(acc, unit(term, fuel))
            return acc
        if expr.is_Mul:
            acc = alg.ONE
            for term in expr.args:
                acc = product(acc, unit(term, fuel))
            return acc
        if expr.func == m.Pow and expr.base == -1 and expr.exp.is_Rational:
            return phase(rational(expr.exp))
        if expr.func == m.Pow and expr.exp.is_Integer and 0 <= expr.exp <= 8:
            base = unit(expr.base, fuel)
            acc = alg.ONE
            for _ in range(int(expr.exp)):
                acc = product(acc, base)
            return acc
        if expr.func in (m.sin, m.cos):
            k, tail = expr.args[0].as_coeff_Mul()
            if tail == m.pi and k.is_Rational:
                angle = rational(k)
                if expr.func == m.cos:
                    return cosine(angle)
                diff = alg.add(phase(angle), alg.scale(phase(-angle), -1))
                return alg.scale(product(phase(-Q(1, 2)), diff), Q(1, 2))
        if radicals:
            a = alg.scale(cosine(Q(1, 4)), 2)
            b = alg.scale(cosine(Q(1, 6)), 2)
            for value, poly in ((2, a), (3, b), (6, product(a, b))):
                if expr == m.sqrt(value):
                    return poly
        raise ValueError("unsupported root term")

    return phase, product, unit


def positive_scale_binomial(m, expr, x, got):
    if (
        type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(got, (tuple, list))
        or len(got) > 32
    ):
        return None
    params = expr.free_symbols - {x}
    if len(params) != 1:
        return None
    (p,) = params
    if type(p) is not m.Symbol or p._assumptions_orig != {"positive": True}:
        return None
    for n, scale, candidate in (
        *((n, m.pi / p, x**n + m.pi / p) for n in (12, 13)),
        *((n, p, (x**n + p) / x) for n in (3, 4)),
    ):
        if expr == candidate:
            break
    else:
        return None
    # For the reciprocal form, x=0 is excluded but cannot be a binomial
    # root (p>0). Normalize every result by the shared positive radius.
    use_radicals = n in (3, 4, 12)
    order = lcm(24 if use_radicals else 4, 2 * n)
    exponent = m.Rational(1, n)
    magnitudes = {m.pi**exponent, p ** (-exponent)} if n in (12, 13) else {p**exponent}
    combined = scale**exponent
    modulus = cyclotomic(order)

    phase, product, unit = field(m, order, radicals=use_radicals)

    def normalized(root):
        if not isinstance(root, m.Expr):
            raise ValueError("unsupported root carrier")
        acc = alg.ZERO
        fuel = [256]
        for term in m.Add.make_args(root):
            factors = list(m.Mul.make_args(term))
            if magnitudes.issubset(factors):
                for factor in magnitudes:
                    factors.remove(factor)
            elif combined in factors:
                factors.remove(combined)
            else:
                raise ValueError("missing positive radius")
            term_poly = alg.ONE
            for factor in factors:
                term_poly = product(term_poly, unit(factor, fuel))
            acc = alg.add(acc, term_poly)
        return alg.divmod_poly(acc, modulus)[1]

    expected = {
        alg.divmod_poly(phase(Q(2 * k + 1, n)), modulus)[1]: k for k in range(n)
    }
    try:
        actual = set()
        for i, root in enumerate(got):
            value = normalized(root)
            if value not in expected:
                return bad("invalid-cyclotomic-binomial-root", candidate=i)
            actual.add(value)
        if missing := expected.keys() - actual:
            k = min(expected[v] for v in missing)
            return bad("missing-cyclotomic-binomial-root", angle=str(Q(2 * k + 1, n)))
        return good()
    except (ValueError, TypeError):
        return None


def scaled_degree_eight(m, expr, x, kw, got):
    if (
        type(x) is not m.Symbol
        or x._assumptions_orig
        or kw.get("domain", m.S.Complexes) != m.S.Complexes
        or not isinstance(got, m.FiniteSet)
        or len(got) > 16
        or expr.free_symbols != {x}
    ):
        return None
    coeff, factors = expr.as_independent(x, as_Add=False)
    allowed = (
        m.Integer(18446744073709551617) * m.sqrt(5),
        m.Integer(92233720368547758085),
    )
    if not (
        factors == x**8 + x
        and coeff in allowed
        or expr in tuple(c * x**8 + c * x for c in allowed)
    ):
        return None
    # x^8+x = x(x^7+1). The seven odd phases and zero exhaust
    # the roots. Phi_28 permits the sine-to-phase conversion using i.
    phase, _, unit = field(m, 28)
    modulus = cyclotomic(28)
    expected = {
        alg.ZERO,
        *(alg.divmod_poly(phase(Q(2 * k + 1, 7)), modulus)[1] for k in range(7)),
    }
    try:
        actual = set()
        for root in got:
            value = alg.divmod_poly(unit(root, [256]), modulus)[1]
            if value not in expected:
                return bad("invalid-degree-eight-root", root=repr(root))
            actual.add(value)
    except (ValueError, TypeError):
        return None
    if actual != expected:
        return bad("incomplete-degree-eight-root-set", expected=8, returned=len(actual))
    return {**good(), "scope": "complete-solution-set"}
