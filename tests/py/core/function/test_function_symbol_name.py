"""``Function(Symbol("f"))`` takes all the symbol's assumptions, including
``commutative=True``, which a plain ``Function("f")`` does not keep: the two
classes differ, as do their applications, as in SymPy."""

import sympy
import sympy_bela.sympy as sympy_bela


def _behavior(m):
    x = m.Symbol("x")
    f = m.Function("f")
    fs = m.Function(m.Symbol("f"))
    fc = m.Function("f", commutative=True)
    fr = m.Function(m.Symbol("f", real=True))
    return [
        fs == f,
        fs == fc,
        fs(x) == f(x),
        fs(x) == fc(x),
        fr == m.Function("f", real=True),
        fs(x).is_commutative,
        f(x).is_commutative,
        str(fs(x)),
        m.srepr(fs(x)),
        sorted(str(e) for e in {f(x), fs(x), fc(x)}),
    ]


def test_function_symbol_name_as_sympy():
    assert _behavior(sympy_bela) == _behavior(sympy)
