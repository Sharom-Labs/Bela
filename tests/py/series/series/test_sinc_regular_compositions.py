"""Finite analytic Sinc compositions: preserve unknown x and original calls.

Certificates use sinc(x)=1-x**2/6+x**4/120+O(x**6), followed by
ordinary Taylor coefficients of the outer functions at 1. Re/Im use bounded
real-linear projection along the requested ray, including complex directions.
No reference exception is accepted as a value and the caller's x stays unknown.
"""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize(
    ("source", "value", "order"),
    [
        ("tan(sinc(x)).nseries(x,0,3)", "tan(1)-(1+tan(1)**2)*x**2/6", 3),
        ("tan(sinc(x**2)).nseries(x,0,3)", "tan(1)", 3),
        ("series(sin(sinc(x**2)),x,0,3)", "sin(1)", 3),
        (
            "tan(sinc(x)).nseries(x,0,5)",
            (
                "tan(1)-(1+tan(1)**2)*x**2/6"
                "+((1+tan(1)**2)/120+tan(1)*(1+tan(1)**2)/36)*x**4"
            ),
            5,
        ),
        (
            "sin(sinc(x)).nseries(x,0,5)",
            "sin(1)-cos(1)*x**2/6+(cos(1)/120-sin(1)/72)*x**4",
            5,
        ),
        ("tan(sinc(x**2)).nseries(x,0,7)", "tan(1)-(1+tan(1)**2)*x**4/6", 7),
        ("sin(sinc(x**2)).nseries(x,0,7)", "sin(1)-cos(1)*x**4/6", 7),
        ("exp(sinc(x)).nseries(x,0,5)", "E-E*x**2/6+E*x**4/45", 5),
        ("atan(sinc(x)).nseries(x,0,5)", "pi/4-x**2/12-x**4/360", 5),
        ("tan(sinc(I*x)).nseries(x,0,3)", "tan(1)+(1+tan(1)**2)*x**2/6", 3),
        (
            "re(sinc(x)).nseries(x,0,5)",
            "1-x**2/6+x**4/120",
            5,
        ),
        ("im(sinc(x)).nseries(x,0,5)", "Integer(0)", 5),
        ("re(sinc((1+I)*x)).nseries(x,0,3)", "Integer(1)", 3),
        ("im(sinc((1+I)*x)).nseries(x,0,3)", "-x**2/3", 3),
        # Re(a*x**k) along x=d*r is Re(a*d**k)*x**k/d**k.
        # These preserve explicit complex directions and nonholomorphic inner
        # Abs; they fail if the caller's unknown x is simply assumed real.
        ("re(sinc(x)).nseries(x,0,3,cdir=1+I)", "Integer(1)", 3),
        ("im(sinc(x)).nseries(x,0,3,cdir=1+I)", "I*x**2/6", 3),
        ("re(sinc(x)).nseries(x,0,3,cdir=I)", "1-x**2/6", 3),
        ("im(sinc(x)).nseries(x,0,3,cdir=I)", "Integer(0)", 3),
        ("re(sinc(Abs(x))).nseries(x,0,3,cdir=I)", "1+x**2/6", 3),
        # Im(sinc(Abs(x))) simplifies to the exact constant zero BEFORE
        # nseries, whose existing constant-expression convention has no O.
        ("im(sinc(Abs(x))).nseries(x,0,3,cdir=I)", "Integer(0)", None),
        ("sinc(Abs(x)).nseries(x,0,3)", "1-x**2/6", 3),
        ("sinc(Abs(x)).nseries(x,0,3,cdir=I)", "1+x**2/6", 3),
        ("sinc(Abs(x)).nseries(x,0,3,cdir=1+I)", "1+I*x**2/6", 3),
    ],
)
def test_regular_analytic_compositions(source, value, order):
    x = s.Symbol("x")
    assert x.is_real is None
    namespace = {**vars(s), "x": x}
    actual = eval(source, namespace)
    expected = eval(value, namespace)
    if order is not None:
        expected += s.O(x**order)
    # Only expand the independent expected polynomial, not the actual result.
    assert actual == expected.expand()
