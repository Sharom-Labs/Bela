"""LaTeX and pretty display of held expressions (UnevaluatedExpr, the
#29400 sign repair adopted from SymPy master), with independent exact-value
certificates for the TeX."""

import re
from fractions import Fraction

import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy import UnevaluatedExpr, latex, symbols
from sympy_bela.sympy.physics.quantum import Commutator, Operator
from sympy_bela.sympy.printing.pretty import pretty as xpretty

from .test_unevaluated_expr_signs import INNERS, OPERATIONS


def latex_value(tex, x):
    """Interpret just scalar TeX arithmetic, independently of either engine.

    No evaluation, parsing, or printer API from SymPy/bela supplies the
    expected value. Reject unsupported syntax rather than silently dropping it.
    """
    source = tex.replace(r"\left", "").replace(r"\right", "")
    tokens = re.findall(r"\\frac|\\cdot|[0-9]+|x|[+\-^(){}]", source)
    assert "".join(tokens) == "".join(source.split()), tex
    position = 0

    def peek():
        return tokens[position] if position < len(tokens) else None

    def take():
        nonlocal position
        token = peek()
        assert token is not None, tex
        position += 1
        return token

    def atom():
        token = take()
        if token in ("(", "{"):
            result = addition()
            assert take() == (")" if token == "(" else "}"), tex
            return result
        if token == r"\frac":
            return atom() / atom()
        if token == "x":
            return x
        assert token.isdecimal(), tex
        return Fraction(token)

    def power():
        result = atom()
        if peek() == "^":
            take()
            exponent = unary()
            assert exponent.denominator == 1, tex
            result **= int(exponent)
        return result

    def unary():
        if peek() in ("+", "-"):
            sign = take()
            result = unary()
            return -result if sign == "-" else result
        return power()

    def multiplication():
        result = unary()
        while peek() is not None and peek() not in ("+", "-", ")", "}"):
            if peek() == r"\cdot":
                take()
                result *= unary()
            else:
                result *= power()  # TeX juxtaposition denotes multiplication.
        return result

    def addition():
        result = multiplication()
        while peek() in ("+", "-"):
            sign = take()
            other = multiplication()
            result = result + other if sign == "+" else result - other
        return result

    result = addition()
    assert position == len(tokens), tex
    return result


@pytest.mark.parametrize("inner", INNERS)
@pytest.mark.parametrize("operation", OPERATIONS)
def test_tex_has_exact_independent_value(inner, operation):
    x = sympy_bela.Symbol("x")
    u = sympy_bela.UnevaluatedExpr(eval(inner, {"x": x}))
    rendered = sympy_bela.latex(eval(operation, {"x": x, "u": u}))
    for value in map(Fraction, [-3, "-1/2", 0, "2/3", 5]):
        held_value = eval(inner, {"x": value})
        expected = eval(operation, {"x": value, "u": held_value})
        assert latex_value(rendered, value) == expected, (inner, operation, rendered)


def upretty(expr, order=None):
    """Unicode pretty-printing"""
    return xpretty(expr, order=order, use_unicode=True, wrap_line=False)


def test_latex_UnevaluatedExpr():
    # The he, he**2, he + 1 and x*he strings are the guarded upstream
    # test_latex.py::test_latex_UnevaluatedExpr.
    x = symbols("x")
    he = UnevaluatedExpr(1 / x)
    assert latex(he - 1) == r"-1 + \frac{1}{x}"
    assert latex(-he + 1) == r"1 - \frac{1}{x}"

    ue1 = UnevaluatedExpr(-2 * x**2 - 9 * x + 5)
    assert latex(1 + ue1) == r"1 + \left(- 2 x^{2} - 9 x + 5\right)"
    assert latex(1 - ue1) == r"1 - \left(- 2 x^{2} - 9 x + 5\right)"

    ue2 = UnevaluatedExpr(-2 * x**2 + 3 * x + 2)
    ue3 = UnevaluatedExpr(-5 * x**2 + 6 * x - 7)
    assert (
        latex(ue2 + ue3)
        == r"\left(- 5 x^{2} + 6 x - 7\right) + \left(- 2 x^{2} + 3 x + 2\right)"
    )
    assert (
        latex(ue2 - ue3)
        == r"- \left(- 5 x^{2} + 6 x - 7\right) + \left(- 2 x^{2} + 3 x + 2\right)"
    )

    u = UnevaluatedExpr(2)
    assert latex(u) == "2"
    assert latex(-u) == "- 2"
    assert latex(2 * u) == r"2 \cdot 2"
    assert latex(-2 * u) == r"- 2 \cdot 2"
    assert latex(x**2 * u) == r"x^{2} \cdot 2"
    assert latex(-(x**2) * u) == r"- x^{2} \cdot 2"

    u = UnevaluatedExpr(-2)
    assert latex(u) == "-2"
    assert latex(-u) == r"- \left(-2\right)"
    assert latex(2 * u) == r"2 \left(-2\right)"
    assert latex(-2 * u) == r"- 2 \left(-2\right)"
    assert latex(x**2 * u) == r"x^{2} \left(-2\right)"
    assert latex(-(x**2) * u) == r"- x^{2} \left(-2\right)"

    u = UnevaluatedExpr(x)
    assert latex(u) == r"x"
    assert latex(-u) == r"- x"
    assert latex(2 * u) == r"2 x"
    assert latex(-2 * u) == r"- 2 x"
    assert latex(x**2 * u) == r"x^{2} x"
    assert latex(-(x**2) * u) == r"- x^{2} x"

    u = UnevaluatedExpr(-x)
    assert latex(u) == "- x"
    assert latex(-u) == r"- \left(- x\right)"
    assert latex(2 * u) == r"2 \left(- x\right)"
    assert latex(-2 * u) == r"- 2 \left(- x\right)"
    assert latex(x**2 * u) == r"x^{2} \left(- x\right)"
    assert latex(-(x**2) * u) == r"- x^{2} \left(- x\right)"

    u = UnevaluatedExpr(x**2)
    assert latex(u) == r"x^{2}"
    assert latex(-u) == r"- x^{2}"
    assert latex(2 * u) == r"2 x^{2}"
    assert latex(-2 * u) == r"- 2 x^{2}"
    assert latex(x**2 * u) == r"x^{2} x^{2}"
    assert latex(-(x**2) * u) == r"- x^{2} x^{2}"

    u = UnevaluatedExpr(-(x**2))
    assert latex(u) == r"- x^{2}"
    assert latex(-u) == r"- \left(- x^{2}\right)"
    assert latex(2 * u) == r"2 \left(- x^{2}\right)"
    assert latex(-2 * u) == r"- 2 \left(- x^{2}\right)"
    assert latex(x**2 * u) == r"x^{2} \left(- x^{2}\right)"
    assert latex(-(x**2) * u) == r"- x^{2} \left(- x^{2}\right)"

    u = UnevaluatedExpr(x * (x + 2))
    assert latex(u) == r"x \left(x + 2\right)"
    assert latex(-u) == r"- x \left(x + 2\right)"
    assert latex(2 * u) == r"2 x \left(x + 2\right)"
    assert latex(-2 * u) == r"- 2 x \left(x + 2\right)"
    assert latex(x**2 * u) == r"x^{2} x \left(x + 2\right)"
    assert latex(-(x**2) * u) == r"- x^{2} x \left(x + 2\right)"

    u = UnevaluatedExpr(-x * (x + 2))
    assert latex(u) == r"- x \left(x + 2\right)"
    assert latex(-u) == r"- \left(- x \left(x + 2\right)\right)"
    assert latex(2 * u) == r"2 \left(- x \left(x + 2\right)\right)"
    assert latex(-2 * u) == r"- 2 \left(- x \left(x + 2\right)\right)"
    assert latex(x**2 * u) == r"x^{2} \left(- x \left(x + 2\right)\right)"
    assert latex(-(x**2) * u) == r"- x^{2} \left(- x \left(x + 2\right)\right)"

    u = UnevaluatedExpr(x + 2)
    assert latex(u) == "x + 2"
    assert latex(-1 * u) == r"- \left(x + 2\right)"
    assert latex(3 * u) == r"3 \left(x + 2\right)"
    assert latex(-3 * u) == r"- 3 \left(x + 2\right)"
    assert latex(x**2 * u) == r"x^{2} \left(x + 2\right)"
    assert latex(-(x**2) * u) == r"- x^{2} \left(x + 2\right)"


def test_pretty_UnevaluatedExpr():
    # The he, he**2, he + 1 and x*he drawings are the guarded upstream
    # test_pretty.py::test_pretty_UnevaluatedExpr.
    x = symbols("x")

    ue1 = UnevaluatedExpr(-2 * x**2 - 9 * x + 5)

    ucode_str = """\
    ⎛     2          ⎞\n\
1 + ⎝- 2⋅x  - 9⋅x + 5⎠\
"""
    assert upretty(1 + ue1) == ucode_str

    ucode_str = """\
    ⎛     2          ⎞\n\
1 - ⎝- 2⋅x  - 9⋅x + 5⎠\
"""
    assert upretty(1 - ue1) == ucode_str

    ue2 = UnevaluatedExpr(-2 * x**2 + 3 * x + 2)
    ue3 = UnevaluatedExpr(-5 * x**2 + 6 * x - 7)

    ucode_str = """\
⎛     2          ⎞   ⎛     2          ⎞\n\
⎝- 5⋅x  + 6⋅x - 7⎠ + ⎝- 2⋅x  + 3⋅x + 2⎠\
"""
    assert upretty(ue2 + ue3) == ucode_str

    ucode_str = """\
  ⎛     2          ⎞   ⎛     2          ⎞\n\
- ⎝- 5⋅x  + 6⋅x - 7⎠ + ⎝- 2⋅x  + 3⋅x + 2⎠\
"""
    assert upretty(ue2 - ue3) == ucode_str

    u = UnevaluatedExpr(2)
    assert upretty(u) == "2"
    assert upretty(-u) == "-2"
    assert upretty(2 * u) == "2⋅2"
    assert upretty(-2 * u) == "-2⋅2"
    assert (
        upretty(x**2 * u)
        == """\
 2  \n\
x ⋅2\
"""
    )
    assert (
        upretty(-(x**2) * u)
        == """\
  2  \n\
-x ⋅2\
"""
    )

    u = UnevaluatedExpr(-2)
    assert upretty(u) == "-2"
    assert upretty(-u) == "-(-2)"
    assert upretty(2 * u) == "2⋅(-2)"
    assert upretty(-2 * u) == "-2⋅(-2)"
    assert (
        upretty(x**2 * u)
        == """\
 2     \n\
x ⋅(-2)\
"""
    )
    assert (
        upretty(-(x**2) * u)
        == """\
  2     \n\
-x ⋅(-2)\
"""
    )

    u = UnevaluatedExpr(x)
    assert upretty(u) == "x"
    assert upretty(-u) == "-x"
    assert upretty(2 * u) == "2⋅x"
    assert upretty(-2 * u) == "-2⋅x"
    assert (
        upretty(x**2 * u)
        == """\
 2  \n\
x ⋅x\
"""
    )
    assert (
        upretty(-(x**2) * u)
        == """\
  2  \n\
-x ⋅x\
"""
    )

    u = UnevaluatedExpr(-x)
    assert upretty(u) == "-x"
    assert upretty(-u) == "-(-x)"
    assert upretty(2 * u) == "2⋅(-x)"
    assert upretty(-2 * u) == "-2⋅(-x)"
    assert (
        upretty(x**2 * u)
        == """\
 2     \n\
x ⋅(-x)\
"""
    )
    assert (
        upretty(-(x**2) * u)
        == """\
  2     \n\
-x ⋅(-x)\
"""
    )

    u = UnevaluatedExpr(x**2)
    assert (
        upretty(u)
        == """\
 2\n\
x \
"""
    )
    assert (
        upretty(-u)
        == """\
  2\n\
-x \
"""
    )
    assert (
        upretty(2 * u)
        == """\
   2\n\
2⋅x \
"""
    )
    assert (
        upretty(-2 * u)
        == """\
    2\n\
-2⋅x \
"""
    )
    assert (
        upretty(x**2 * u)
        == """\
 2  2\n\
x ⋅x \
"""
    )
    assert (
        upretty(-(x**2) * u)
        == """\
  2  2\n\
-x ⋅x \
"""
    )

    u = UnevaluatedExpr(-(x**2))
    assert (
        upretty(u)
        == """\
  2\n\
-x \
"""
    )
    assert (
        upretty(-u)
        == """\
 ⎛  2⎞\n\
-⎝-x ⎠\
"""
    )
    assert (
        upretty(2 * u)
        == """\
  ⎛  2⎞\n\
2⋅⎝-x ⎠\
"""
    )
    assert (
        upretty(-2 * u)
        == """\
   ⎛  2⎞\n\
-2⋅⎝-x ⎠\
"""
    )
    assert (
        upretty(x**2 * u)
        == """\
 2 ⎛  2⎞\n\
x ⋅⎝-x ⎠\
"""
    )
    assert (
        upretty(-(x**2) * u)
        == """\
  2 ⎛  2⎞\n\
-x ⋅⎝-x ⎠\
"""
    )

    u = UnevaluatedExpr(x * (x + 2))
    assert upretty(u) == "x⋅(x + 2)"
    assert upretty(-u) == "-x⋅(x + 2)"
    assert upretty(2 * u) == "2⋅x⋅(x + 2)"
    assert upretty(-2 * u) == "-2⋅x⋅(x + 2)"
    assert (
        upretty(x**2 * u)
        == """\
 2          \n\
x ⋅x⋅(x + 2)\
"""
    )
    assert (
        upretty(-(x**2) * u)
        == """\
  2          \n\
-x ⋅x⋅(x + 2)\
"""
    )

    u = UnevaluatedExpr(-x * (x + 2))
    assert upretty(u) == "-x⋅(x + 2)"
    assert upretty(-u) == "-(-x⋅(x + 2))"
    assert upretty(2 * u) == "2⋅(-x⋅(x + 2))"
    assert upretty(-2 * u) == "-2⋅(-x⋅(x + 2))"
    assert (
        upretty(x**2 * u)
        == """\
 2             \n\
x ⋅(-x⋅(x + 2))\
"""
    )
    assert (
        upretty(-(x**2) * u)
        == """\
  2             \n\
-x ⋅(-x⋅(x + 2))\
"""
    )

    u = UnevaluatedExpr(x + 2)
    assert upretty(u) == "x + 2"
    assert upretty(-1 * u) == "-(x + 2)"
    assert upretty(3 * u) == "3⋅(x + 2)"
    assert upretty(-3 * u) == "-3⋅(x + 2)"
    assert (
        upretty(x**2 * u)
        == """\
 2        \n\
x ⋅(x + 2)\
"""
    )
    assert (
        upretty(-(x**2) * u)
        == """\
  2        \n\
-x ⋅(x + 2)\
"""
    )


def test_latex_commutator():
    A = Operator("A")
    B = Operator("B")
    comm = Commutator(B, A)
    assert latex(comm.doit()) == r"- \left(A B - B A\right)"
