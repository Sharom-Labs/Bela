"""The `polar` assumption (`Symbol(..., polar=True)`, `is_polar`) and its
uses in log expansion, powers and powsimp, as in SymPy."""

import sympy
import sympy_bela.sympy as sympy_bela


def _facts(m):
    p = m.Symbol("p", polar=True)
    x = m.Symbol("x")
    y = m.Symbol("y", positive=True)
    return [
        p.is_polar,
        p.assumptions0,
        x.is_polar,
        m.Symbol("q", polar=False).assumptions0,
        m.exp_polar(x).is_polar,
        m.polar_lift(x).is_polar,
        (p * 2).is_polar,
        (p * y).is_polar,
        (x * y).is_polar,
        (p**2).is_polar,
        (p + 1).is_polar,
        m.Integer(2).is_polar,
        m.pi.is_polar,
        m.Max(p, 2).is_polar,
    ]


def test_polar_facts_as_sympy():
    assert _facts(sympy_bela) == _facts(sympy)


def _uses(m):
    x, y = m.symbols("x y", polar=True)
    z = m.Symbol("z")
    p = m.Symbol("p", polar=True)
    return [
        str(m.log(x * y).expand()),
        str(m.log(x**z).expand()),
        str((p**z) ** 2),
        str((p ** m.Rational(1, 2)) ** z),
        str(m.powsimp(p**z * p**2)),
        str(m.powsimp(2 ** (2 * z) * p ** (2 * z))),
        str(m.powdenest((p**z) ** 3)),
        str(m.powdenest((p * x) ** z)),
    ]


def test_polar_uses_as_sympy():
    assert _uses(sympy_bela) == _uses(sympy)
