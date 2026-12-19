"""`Basic.replace` (every query and value form, `map`, `simultaneous`,
`exact`, host callbacks returning non-SymPy values), `Basic.has_free`
(through `iterfreeargs` and `as_dummy`) and the `as_coeff_add` methods give
SymPy's results, result types and errors."""

import pytest
from compat_imports import import_compat


def run(mod):
    S = import_compat(mod)
    x, y, z = S.symbols("x y z")
    a, b = S.Wild("a"), S.Wild("b")
    f = S.Function("f")
    g = S.Function("g")
    sin, cos, log, exp, tan = S.sin, S.cos, S.log, S.exp, S.tan
    out = []

    def t(label, fn):
        try:
            r = fn()
            out.append((label, repr(r) + " " + type(r).__name__))
        except Exception as e:  # noqa: BLE001 - every error is compared
            out.append((label, type(e).__name__ + ": " + str(e)))

    e = log(sin(x)) + tan(sin(x**2))
    t(8, lambda: e.replace(lambda expr: expr.is_Number, lambda expr: expr**2))
    t(9, lambda: (x * (x * y + 1)).replace(x * y, y * x, map=True))
    t(10, lambda: (x * y + x * y * z).replace(x * a, a, exact=True))
    t(11, lambda: (x * y + x * y * z).replace(x * a, a, exact=False))
    t(12, lambda: (x + y).replace(x, 1))
    t(13, lambda: (x + y).replace(1, x))
    t(14, lambda: (x + y).replace("x", 2))
    t(15, lambda: (x + y).replace(S.Symbol, 2))
    t(16, lambda: (x + y).replace(lambda e: True, 2))
    t(17, lambda: x.replace(lambda e: True, lambda e: 5))
    t(18, lambda: (x + 2).replace(lambda e: e.is_Integer, lambda e: int(e) + 1))
    t(
        19,
        lambda: (x + 2).replace(lambda e: e.is_Integer, lambda e: int(e) + 1, map=True),
    )
    t(20, lambda: (f(x) + f(y)).replace(f, cos))
    t(21, lambda: (f(x) + f(y)).replace(f, lambda *args: args[0] ** 2, map=True))
    t(22, lambda: (2 * x + 3 * y).replace(a * x + b * y, b - a))
    t(23, lambda: (2 * x + 3 * y).replace(a * x + b * y, lambda a, b: a + b))
    t(24, lambda: (x**2 + 1).replace(lambda e: e.is_Pow, lambda e: e.base))
    t(
        25,
        lambda: (1 + x + x**2).replace(
            lambda e: e == x, lambda e: x**2, simultaneous=False
        ),
    )
    t(
        26,
        lambda: (1 + x + x**2).replace(
            lambda e: e == x, lambda e: x**2, simultaneous=True
        ),
    )
    t(27, lambda: (x * y).replace(S.Mul, S.Add))
    t(28, lambda: (x * y).replace(S.Mul, S.Lambda((x, y), x - y)))
    t(29, lambda: (x + y).replace(S.Symbol, lambda: 1))
    t(30, lambda: (x + y).replace(x + a, 3, map=1))
    t(31, lambda: S.Integral(f(x), (x, 0, 1)).replace(f, sin))
    t(
        32,
        lambda: (sin(x) + cos(y)).replace(
            S.functions.elementary.trigonometric.TrigonometricFunction, exp
        ),
    )
    t(33, lambda: (x + y).replace(lambda e: {} if e == x else None, lambda e: 7))
    t(34, lambda: (x + y).replace(x, lambda: 1))
    t(35, lambda: (x + y).replace(lambda e: e.is_Symbol, 3))
    t(36, lambda: S.Tuple(x, y).replace(x, y))
    t(37, lambda: (x * y + sin(x)).replace(a * sin(b), a))
    t(38, lambda: (x + y).replace(a, a + 1))
    t(39, lambda: (x + y).replace(x, x, map=True))
    i = S.Integral(f(x), (f(x), 1, g(y)))
    t(40, lambda: i.has_free(g(y)))
    t(41, lambda: i.has_free(x, f(x)))
    t(42, lambda: i.has_free(g))
    t(43, lambda: (x + y + 1).has_free(y + 1))
    t(44, lambda: (x + y).has_free([x]))
    t(45, lambda: (x + y).has_free())
    t(46, lambda: (x + y).has_free(x, [y]))
    t(47, lambda: (x + y).has_free({x: 1}))
    t(48, lambda: (x + 1).has_free(1))
    t(49, lambda: S.Sum(x * y, (x, 1, 3)).has_free(x))
    t(50, lambda: S.Sum(x * y, (x, 1, 3)).has_free(y))
    t(52, lambda: S.Sum(x * y, (x, 1, 3)).has_free(S.Symbol))
    t(53, lambda: (x + y).has_free("x"))
    t(55, lambda: S.Integral(x, (x, y, 1)).has_free(y))
    t(56, lambda: S.Integral(x, x).has_free(x))
    t(57, lambda: (x + y).has_free((x,)))
    t(58, lambda: S.Integral(x, (x, 0, x)).has_free(x))
    t(59, lambda: S.Lambda(x, x + S.Symbol("_0")).has_free(S.Symbol("_0")))
    cases = [
        (x + 3, ()),
        (x + 3, (x,)),
        (x + y + 3, (x,)),
        (S.Integer(3), ()),
        (S.Integer(3), (x,)),
        (S.Float(2.5), ()),
        (S.oo, ()),
        (S.oo, (x,)),
        (x, ()),
        (x, (y,)),
        (x, (x,)),
        (S.pi, ()),
        (x + y, (z,)),
        (S.Add(x, 2, evaluate=False), ()),
        (S.Rational(1, 2) + x * y, (y,)),
        (S.Float(2.5) + x, ()),
        (sin(x) + 2, (x,)),
        (x * y, (x,)),
        (S.Integral(x, x) + 1, (x,)),
        (x + y + z + 1, (x, y)),
        (S.Integer(0), ()),
        (S.nan, ()),
        (S.zoo, (x,)),
    ]
    for k, (ex, deps) in enumerate(cases):
        t(60 + k, lambda ex=ex, deps=deps: ex.as_coeff_add(*deps))
    return out


_SYMPY = dict(run("sympy"))
_BELA = dict(run("sympy_bela"))


@pytest.mark.parametrize("label", sorted(_SYMPY))
def test_matches_sympy(label):
    assert _BELA[label] == _SYMPY[label]
