"""`comp(z1, z2, tol)` agrees with SymPy's."""

import sympy
import sympy_bela.sympy as sympy_bela


def _cases(m):
    a = m.sqrt(2).n(7)
    z = m.sqrt(2) + m.sqrt(3) * m.I
    return [
        m.comp(a, 1.4142129),
        m.comp(a, 1.4142130),
        m.comp(a, 1.4142141),
        m.comp(a, 1.4142142),
        m.comp(m.sqrt(2).n(2), "1.4"),
        m.comp(m.sqrt(2).n(2), m.Float(1.4, 2), ""),
        m.comp(m.sqrt(2).n(2), 1.4, ""),
        m.comp(m.sqrt(2).n(2), m.Float(1.4, 3), ""),
        m.comp(z, 1.4 + 1.7 * m.I, 0.1),
        m.comp(z, (1.5 + 1.7 * m.I) * 0.89, 0.1),
        m.comp(z, (1.5 + 1.7 * m.I) * 1.07, 0.1),
        [
            (i, j)
            for i in range(130, 150)
            for j in range(170, 180)
            if m.comp(z.n(3), i / 100.0 + m.I * j / 100.0)
        ],
        m.comp(0, 0.0),
        m.comp(m.pi.n(4), 3.14, 0.001),
        m.comp(m.pi.n(4), 3.14, 0.0005),
        m.comp(1 / m.pi.n(4), 0.3183, 1e-5),
        m.comp(m.Rational(1, 3), m.Rational(1, 3)),
        m.comp(m.Rational(1, 3), m.Rational(1, 2)),
    ]


def test_comp_as_sympy():
    assert _cases(sympy_bela) == _cases(sympy)
