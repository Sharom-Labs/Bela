"""AddWithLimits._eval_factor extracts only commutative constants."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


def namespace(module, commutative):
    ns = public(module)
    ns.update(
        x=module.Symbol("x"),
        y=module.Symbol("y"),
        B=module.Symbol("B", commutative=commutative),
        C=module.Symbol("C", commutative=commutative),
    )
    return ns


@pytest.mark.parametrize("commutative", [False, True])
@pytest.mark.parametrize(
    "expression",
    [
        "x*B",
        "x/B",
        "y*x*B",
        "x*B*C",
        "ff(0,x)*B",
    ],
)
@pytest.mark.parametrize(
    "limits",
    [
        "Integral(e,x)",
        "Integral(e,(x,1,3),(y,1,2))",
        "Sum(e,(x,1,3))",
        "Sum(e,(x,1,3),(y,1,2))",
    ],
)
def test_factor_limits_noncommutative_constants(
    commutative, expression, limits, sympy_reference
):
    def run(module):
        ns = namespace(module, commutative)
        ns["e"] = eval(expression, ns)
        e = eval(limits, ns)
        return module.srepr(module.factor(e))

    expected = sympy_reference.expected_value(
        (
            "test_factor_limits_noncommutative_constants",
            commutative,
            expression,
            limits,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected


@pytest.mark.parametrize("commutative", [False, True])
@pytest.mark.parametrize(
    "expression",
    [
        "ff(0,x)*B",
        "ff(0,x)/B",
        "y*ff(0,x)*B",
        "sin(x)*B",
        "1/B+Abs(x)",
        "(Rational(2,3)*x+1/x)**B",
        "B*uppergamma(x,0)",
    ],
)
def test_integrate_noncommutative_factor_fallback(
    commutative, expression, sympy_reference
):
    def run(module):
        ns = namespace(module, commutative)
        return module.srepr(module.integrate(eval(expression, ns), ns["x"]))

    expected = sympy_reference.expected_value(
        (
            "test_integrate_noncommutative_factor_fallback",
            commutative,
            expression,
        ),
        lambda: run(sympy),
    )
    found = run(sympy_bela)
    if commutative and expression == "(Rational(2,3)*x+1/x)**B":
        # SymPy leaves this one unsolved.
        assert "Integral(" in expected and "Integral(" not in found
        ns = namespace(sympy_bela, commutative)
        f = eval(expression, ns)
        x, b = ns["x"], ns["B"]
        derivative = sympy_bela.integrate(f, x).diff(x)
        for exponent in ("1/2", "7/3", "-3/4", "-2", "1", "0"):
            for point in ("3/7", "11/5", "-11/5"):
                at = {b: sympy_bela.Rational(exponent), x: sympy_bela.Rational(point)}
                difference = (derivative - f).subs(at).evalf(20, chop=1e-15)
                assert abs(difference) < 1e-12
        return
    # SymPy leaves the integral of 1 in a sum.
    one = "Integral(Integer(1), Tuple(Symbol('x')))"
    if commutative and expression == "1/B+Abs(x)":
        assert one in expected
        expected = expected.replace(one, "Symbol('x')")
    assert found == expected
