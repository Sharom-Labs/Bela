"""The Python comparison operators of numbers (``Float._Frel``,
``Rational._Rrel``: exact for a Float and a Rational), ``N`` of a string,
``round`` of a numeric zero, ``is_comparable`` and relationals in
arithmetic constructors: against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

A = "S('6506833320952669167898688709329/5070602400912917605986812821504')"

CASES = [
    *[f"Float(Rational(Float({A}, {i}))) < {A}" for i in (10, 15, 17, 20, 25, 30)],
    *[f"Float(Rational(Float({A}, {i}))) > {A}" for i in (15, 30)],
    *[f"{A} > Float(Rational(Float({A}, {i})))" for i in (15, 30)],
    *[f"{A} <= Float(Rational(Float({A}, {i})))" for i in (15, 30)],
    f"Lt(Float(Rational(Float({A}, 30))), {A})",
    f"Float({A}.p, '')/Float({A}.q, '') <= {A}",
    f"Float({A}.p, '')/Float({A}.q, '') < {A}",
    f"Float({A}.p, '')/Float({A}.q, '') >= {A}",
    "Float(1.5) < Rational(3, 2)",
    "Float(1.5) <= Rational(3, 2)",
    "Float(1.5) < 2",
    "2 > Float(1.5)",
    "Float(1.5) < sqrt(2)",
    "Float('1.4142135623730951') < sqrt(2)",
    "Float('1.4142135623730951', 30) < sqrt(2)",
    "Float(1.5) < oo",
    "Float(1.5) < pi",
    "Float(1.5) < x",
    "Rational(1, 3) < Float(0.3333333333333333)",
    "Rational(1, 3) < Rational(1, 2)",
    "Integer(2) < Rational(5, 2)",
    "N('2**.5', 30)",
    "N('0.1', 30)",
    "N(sqrt(2), 20)",
    "S.Zero.round(2)",
    "(cos(1)**2 + sin(1)**2 - 1).round(2)",
    "exp((cos(2)**2 + sin(2)**2)*I*pi).round(2)",
    "(cos(1)**2 + sin(1)**2 - 1).is_comparable",
    "(1 + (cos(1)**2 + sin(1)**2 - 1)*I).is_comparable",
    "sqrt(2).is_comparable",
    "(1 + I).is_comparable",
    "simplify(Eq(1 + (cos(1)**2 + sin(1)**2 - 1)*I, 0))",
    *[
        f"{op}{c}(x, y))"
        for c in ("Eq", "Ne", "Lt", "Ge")
        for op in ("Add(0, ", "Mul(1, ")
    ],
    "Pow(1, Lt(x, y))",
    "Pow(Lt(x, y), 1)",
    "Add(0, Lt(x, y), evaluate=False)",
    # Float has no __radd__: Expr.__radd__ keeps Add(0, 0.0) a Float.
    "0 + Float(0.0)",
    "0 - Float(0.0)",
    "0.0 + Float(0.0)",
    "1 - Float(1.0)",
    "Float(0.0) + 0",
    # Expr.__complex__ of an unevaluated number: its as_real_imag().
    "complex(erf(zoo))",
    "complex(re(erf(zoo)) + 1)",
    # ... which orders the terms (Expr.as_terms).
    "1 + erf(zoo)",
    "str(1 + erf(zoo) + x)",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"))
    try:
        v = eval(src, ns)
        if isinstance(v, (bool, type(None))):
            return repr(v)
        return M.srepr(v) + " | " + str(v)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_number_operators(src):
    assert run(sympy_bela, src) == run(sympy, src)


def test_float_rational_issue_8245():
    # every Float on the boundary agrees with its exact value
    a = sympy_bela.S("6506833320952669167898688709329/5070602400912917605986812821504")
    for i in range(31):
        f = sympy_bela.Float(sympy_bela.Rational(sympy_bela.Float(a, i)))
        assert (f < a) == (sympy_bela.Rational(f) < a)
        assert (-f < -a) == (sympy_bela.Rational(-f) < -a)


def test_number_floor_and_ceiling_methods():
    assert sympy_bela.Rational(7, 3).floor() == 2
    assert sympy_bela.Float(2.5).ceiling() == 3
    assert sympy_bela.oo.floor() is sympy_bela.oo
