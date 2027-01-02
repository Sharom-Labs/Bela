"""Rewrites of exponential integrals and Bessel functions against the function.

SymPy's forms hold on a part of the plane only, see
docs/known-differences/rewrites-of-exponential-integrals-and-bessel-functions-hold-on-part-of-the-plane.md
"""

import re

import sympy_bela.sympy as sp

SOURCE = re.compile(
    r"(?P<function>(?:Ei|Si|Ci|Shi|Chi|expint|bessel[ijky])\(.*\))\.rewrite\((?P<target>[^()]*)\)"
)
POINTS = [
    sp.Rational(3, 2) + sp.I / 3,
    sp.Rational(-7, 5) + sp.I / 4,
    sp.Rational(-6, 5) - sp.I / 3,
    sp.Rational(4, 5) - sp.I,
]


def _jn(order, x):
    return sp.sqrt(sp.pi / 2) / sp.sqrt(x) * sp.besselj(order + sp.S.Half, x)


def _yn(order, x):
    return sp.sqrt(sp.pi / 2) / sp.sqrt(x) * sp.bessely(order + sp.S.Half, x)


# bessely needs an order that is not an integer.
KEPT = {f"besseli({order}, x).rewrite('bessely')" for order in ("y", "n", "3")}


def _value(symbol, point, k):
    if symbol.is_integer:
        return 2
    if symbol.is_positive:
        return abs(sp.re(point))
    if symbol.is_real:
        return sp.re(point)
    return point + sp.Rational(k, 3)


def is_rewrite_on_the_plane(source):
    return SOURCE.fullmatch(source) is not None


def assert_same_values(source, namespace):
    """The rewritten form is another form, with the function's values."""
    function = eval(SOURCE.fullmatch(source)["function"], namespace)
    form = eval(source, namespace)
    if form == function:
        # No form of the asked kind holds for every order and argument.
        assert source in KEPT, source
        return
    # Spherical functions of a fractional order have no numeric value.
    difference = function - form.replace(sp.jn, _jn).replace(sp.yn, _yn)
    if difference == 0:
        return
    symbols = sorted(difference.free_symbols, key=str)
    assert symbols, source
    for point in POINTS:
        values = {s: _value(s, point, k) for k, s in enumerate(symbols)}
        assert abs(difference.subs(values).n(20)) < 1e-12, (source, values)
