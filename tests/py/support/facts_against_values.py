"""Facts about expressions with symbols, compared with the values they take.

A True or False fact has to hold for every value of the symbols that their
assumptions allow. The values are chosen to be inconvenient: zeros, units,
infinities, and the numbers for which a power or a root becomes an integer,
real, or imaginary.

One convention is not tested: the tangent and its relatives count as extended
real for all real arguments, as in SymPy, also at the poles.
"""

import itertools

from sympy_bela.sympy import (
    Abs, E, I, Max, Min, Mod, Rational, S, Symbol, acos, arg, asin, asinh, atan, beta, binomial,
    ceiling, conjugate, cos, cosh, cot, coth, csch, exp, factorial, floor, frac, gamma, im, log, nan,
    oo, pi, polygamma, re, rf, sech, sign, sin, sinh, sqrt, tan, tanh, zeta, zoo,
)

SYMBOLS = {
    name: Symbol(name, **assumptions)
    for name, assumptions in {
        "z": {},
        "w": {"extended_real": False, "complex": True},
        "x": {"complex": True},
        "nzc": {"complex": True, "zero": False},
        "r": {"real": True},
        "nzr": {"real": True, "zero": False},
        "p": {"positive": True},
        "ng": {"negative": True},
        "nn": {"nonnegative": True},
        "np": {"nonpositive": True},
        "m": {"integer": True},
        "pm": {"integer": True, "positive": True},
        "ev": {"even": True},
        "od": {"odd": True},
        "q": {"rational": True},
        "ir": {"irrational": True},
        "ni": {"real": True, "integer": False},
        "al": {"algebraic": True},
        "tr": {"transcendental": True},
        "i": {"imaginary": True},
        "er": {"extended_real": True},
        "ep": {"extended_positive": True},
        "en": {"extended_negative": True},
        "inf": {"infinite": True, "extended_real": True},
        "ix": {"infinite": True},
    }.items()
}

ROOT = (-1) ** Rational(1, 4)
VALUES = [
    S.Zero, S.One, S.NegativeOne, S(2), S(-2), S(3), S(-3), S(4), S(6), S(8), S.Half, -S.Half,
    Rational(3, 2), Rational(-1, 3), sqrt(2), -sqrt(2), 1 + sqrt(2), pi, -pi, pi / 2, 2 * pi,
    4 * pi, pi / 2 / log(2), log(2) / log(Rational(3, 2)), log(2), -log(3), E, 1 / pi, I, -I, 2 * I,
    I / 2, I * pi, 2 * I * pi, -I * pi / 2, I * log(2), I * pi / log(2), 1 + I, (1 + I) / 2, 1 - I,
    ROOT, -(ROOT**3), exp(I), exp(-I), 1 + I * pi, exp(pi), -exp(pi), oo, -oo,
]

CONSTANTS = [
    S.One, S(-1), S(2), S(-2), S(3), S.Half, -S.Half, Rational(1, 3), Rational(3, 2), sqrt(2), pi, E,
    I, -I, 2 * I, 1 + I, -exp(pi), I * pi, I / 2,
]

FUNCTIONS = [
    exp, log, sin, cos, tan, cot, sinh, cosh, tanh, asin, acos, atan, Abs, re, im, sign, arg,
    conjugate, floor, ceiling, frac, lambda u: Mod(u, 3), lambda u: Mod(u, S.Half), sqrt,
    sech, csch, coth, asinh, lambda u: sign(u) ** 2, lambda u: sign(u) ** -4,
]

# Asked at the symbols themselves only: most values are slow or unknown.
FACTORIALS = [
    gamma, factorial, lambda u: polygamma(0, u), lambda u: polygamma(1, u), lambda u: rf(S.Half, u),
    lambda u: rf(u, 2), lambda u: beta(u, 1 - u), lambda u: zeta(2, u), lambda u: binomial(S.Half, u),
    lambda u: binomial(u, 3), lambda u: binomial(u, 1 - u),
]

FACTS = [
    "zero", "nonzero", "positive", "negative", "nonnegative", "nonpositive", "real", "imaginary",
    "integer", "noninteger", "even", "odd", "rational", "irrational", "algebraic",
    "transcendental", "finite", "infinite", "complex", "extended_real", "extended_positive",
    "extended_negative", "extended_nonnegative", "extended_nonpositive", "extended_nonzero",
    "prime", "composite",
]


def fits(symbol, value):
    return all(
        getattr(value, "is_" + fact) == known
        for fact, known in symbol.assumptions0.items()
        if fact not in ("commutative", "hermitian", "antihermitian")
        and not (fact == "algebraic" and value.is_irrational and value.is_algebraic is None)
    )


# A symbol is infinite only where its assumptions speak of infinity.
ALLOWED = {
    name: [v for v in VALUES if fits(s, v) and (v.is_finite or name in ("er", "ep", "en", "inf", "ix"))]
    for name, s in SYMBOLS.items()
}


def truths(value):
    """What the digits of a value say about it: a dictionary of facts. Whether
    it is rational is only said for those with a small denominator."""
    if value in (oo, -oo, zoo):
        real = value is not zoo
        out = dict.fromkeys(FACTS, False)
        out.update(infinite=True, extended_real=real, extended_nonzero=real)
        for fact, holds in [("positive", value is oo), ("negative", value is -oo)]:
            out["extended_" + fact] = holds
        out["extended_nonnegative"] = value is oo
        out["extended_nonpositive"] = value is -oo
        del out["noninteger"]
        return out
    digits = value.evalf(40)
    if digits.is_finite is not True or digits.free_symbols:
        return None
    a, b = digits.as_real_imag()
    if not (a.is_Number and b.is_Number) or abs(a) > 10**12 or abs(b) > 10**12:
        return None
    tiny = Rational(1, 10**25)
    # Too close to call.
    if any(0 < abs(u) < Rational(1, 10**9) and abs(u) > Rational(1, 10**36) for u in (a, b)):
        return None
    real, zero = abs(b) < tiny, abs(a) < tiny and abs(b) < tiny
    nearest = a.round()
    integer = real and abs(a - nearest) < tiny
    out = {
        "zero": zero, "real": real, "extended_real": real, "finite": True, "infinite": False,
        "complex": True, "imaginary": abs(a) < tiny and not zero, "integer": integer,
        "nonzero": real and not zero, "extended_nonzero": real and not zero,
        "even": integer and nearest % 2 == 0, "odd": integer and nearest % 2 == 1,
        "noninteger": real and not integer,
    }
    for prefix in ("", "extended_"):
        out[prefix + "positive"] = real and not zero and bool(a > 0)
        out[prefix + "negative"] = real and not zero and bool(a < 0)
        out[prefix + "nonnegative"] = real and (zero or bool(a > 0))
        out[prefix + "nonpositive"] = real and (zero or bool(a < 0))
    if real and any(abs(a * k - (a * k).round()) < tiny for k in (1, 2, 3, 4, 9)):
        out.update(rational=True, irrational=False, algebraic=True, transcendental=False)
    if not real:
        out.update(rational=False, irrational=False)
    if not integer or nearest < 2:
        out.update(prime=False, composite=False)
    return out


def expressions():
    """Pairs of an expression and the names of its symbols."""
    s = SYMBOLS
    for name, u in s.items():
        for f in FUNCTIONS:
            yield f(u), (name,)
            yield f(I * u), (name,)
            yield f(u + I), (name,)
        if u.is_extended_real:
            yield Max(u, 2), (name,)
            yield Min(u, 0), (name,)
        for f in FACTORIALS:
            yield f(u), (name,)
        for a in CONSTANTS:
            # A half of an integer may be an integer.
            yield a ** (u / 2), (name,)
            if abs(a) < 5:  # exp(pi)**(-3*exp(pi)/2) is taken for zero
                yield a ** (3 * u / 2), (name,)
            yield a * u, (name,)
            yield a + u, (name,)
            yield a**u, (name,)
            yield u**a, (name,)
            yield I * u**a, (name,)
            yield a ** (I * u), (name,)
            yield exp(I * u) ** a, (name,)
            yield a / u, (name,)
            yield (u + 1) ** a, (name,)
            yield a - a**3 + u, (name,)
        yield 4 * u / 3, (name,)
        yield 3 * u / 2, (name,)
        yield (u + 1) * u, (name,)
        yield u**u, (name,)
        yield ROOT * u - ROOT**3, (name,)
    for (one, u), (two, v) in itertools.product(s.items(), repeat=2):
        yield u**v, (one, two)
        if one < two:
            yield u * v, (one, two)
            yield u + v, (one, two)
            yield I * u * v, (one, two)
            yield Max(u, v) if u.is_extended_real and v.is_extended_real else u - I * v, (one, two)
        else:
            yield u / v, (one, two)
            yield u * v ** Rational(1, 3), (one, two)


def violations(expression, names):
    """The facts that a value contradicts: (fact, claimed, values, value)."""
    claimed = {f: k for f in FACTS if (k := getattr(expression, "is_" + f)) is not None}
    if not claimed or not expression.free_symbols:
        return
    names = [n for n in names if SYMBOLS[n] in expression.free_symbols]
    for values in itertools.product(*(ALLOWED[n] for n in names)):
        there = expression.xreplace({SYMBOLS[n]: v for n, v in zip(names, values)})
        if there.has(nan) or there.has(oo, -oo, zoo) and there not in (oo, -oo, zoo):
            continue
        known = truths(there)
        if known is None:
            continue
        if there is zoo and expression.has(tan, cot):
            continue
        for fact, claim in claimed.items():
            if fact in known and known[fact] != claim:
                yield fact, claim, values, there
