"""Relationals and Boolean logic behave as SymPy's: each case runs in both
libraries and must give the same str, srepr and class (or the same error)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from inequality_display import display_expected
from module_namespace import public

CASES = [
    "Eq(nan, nan)",
    "Eq(x, x)",
    "x**2 >= 0",
    "x & y | ~x",
    "(x < 1) & (x >= 1)",
    "(x < 1) | (x >= 1)",
    "And(x < 1, y > 2, x < 1)",
    "Or(z, x, y, z)",
    "Not(Not(x))",
    "Not(x < y)",
    "Not(Eq(x, y))",
    "Xor(x, y, x)",
    "Xor(x, True)",
    "Xor(x < 1, x >= 1)",
    "Implies(x < 1, x < 1)",
    "Implies(x < 1, x >= 1)",
    "Equivalent(x, x < 1, x < 1)",
    "Equivalent(x, True)",
    "Eq(x + 1, x + 1)",
    "Eq(2*x, x + x)",
    "Eq(pi, 3)",
    "Eq(sqrt(2), 1.4142135623730951)",
    "Ne(p, -1)",
    "p > -1",
    "p >= 0",
    "-p < 0",
    "oo > x",
    "Lt(-oo, x)",
    "(x < 1).canonical",
    "(1 > x).canonical",
    "(-y < x).canonical",
    "(-y > x).canonical",
    "(-y < -x).canonical",
    "Eq(-x, y).canonical",
    "Eq(x, -y).canonical",
    "Eq(x < y, y > x).canonical",
    "(x < 1).reversedsign",
    "(x < 1).reversed",
    "(x < 1).negated",
    "x + y < 2*z",
    "And(x > 0, x < oo)",
    "And(x < -oo, y < 2)",
    "And(x >= -oo, y < 2)",
    "(x < 1) | (y > 2)",
    "Eq(true, false)",
    "Eq(x, true)",
    "Ne(true, true)",
    "And()",
    "Or()",
    "And(x)",
    "(x > y).subs(x, y)",
    "Eq(x, 2).subs(x, 2)",
    "And(x < 1, y < 2).subs(x, 0)",
    "Eq(I, 2)",
    "S(1) < 2",
    "S.Half > Rational(1, 3)",
    "Float(1.5) <= 1.5",
    "E < pi",
    "Eq(1, 1.0)",
    "Eq(S(2), 2.0)",
    "Ne(2, 2.0)",
    "And(x, 1)",
    "Or(x, 0)",
    "Eq(x*y, y*x)",
    "I < 1",
    "nan < 1",
    "x < true",
    "true < x",
    "And(x + 1, y)",
    "bool(x < 1)",
    "Implies(x)",
    "~(x > 1) & (y <= 2)",
    "Eq(x, 1, evaluate=False)",
    "Lt(1, 2, evaluate=False)",
    "S.true & S.false",
    "true | x",
    "x >> y",
    "x << y",
    "x ^ y ^ z",
    "Eq(Tuple(1, 2), Tuple(1, 2))",
    "Eq(Tuple(1, 2), Tuple(1, x))",
    "Eq(Tuple(1, 2), 2)",
]


def run(lib, src):
    x, y, z = lib.symbols("x y z")
    p = lib.Symbol("p", positive=True)
    ns = public(lib)
    ns.update(x=x, y=y, z=z, p=p, true=lib.true, false=lib.false)
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__, str(e))
    if isinstance(r, bool):
        return ("bool", r)
    return (type(r).__name__, str(r), lib.srepr(r))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == display_expected(__name__, run(sympy, src))


def test_relational_api():
    x = sympy_bela.Symbol("x")
    r = x < 1
    assert r.lhs == x and r.rhs == 1 and r.rel_op == "<"
    assert r.gts == 1 and r.lts == x
    assert sympy_bela.Rel(x, 1, ">=") == sympy_bela.Ge(x, 1)
    assert sympy_bela.S.true is sympy_bela.true and bool(sympy_bela.true) and not sympy_bela.false
    assert sympy_bela.true == True
    assert hash(sympy_bela.true) == hash(True)
    assert sympy_bela.sympify(True) is sympy_bela.true
    assert sympy_bela.sympify("x < 1") == sympy_bela.Lt(x, 1)
