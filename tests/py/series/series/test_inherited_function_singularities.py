"""Inherited behaviour and independently certified finite Sinc corrections."""

import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("function", ["exp_polar", "sinc"])
@pytest.mark.parametrize("argument", ["x", "x**2", "1+x", "exp(x)"])
@pytest.mark.parametrize(
    "operation",
    [
        "f.is_meromorphic(x,0)",
        "f.as_leading_term(x)",
        "limit(f,x,0)",
        "series(sin(f),x,0,3)",
        "tan(f).nseries(x,0,3)",
        "erfi(f).nseries(x,0,3)",
        "re(f).nseries(x,0,3)",
    ],
)
def test_inherited_function_singularities(
    function, argument, operation, sympy_reference
):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            ns["f"] = eval(f"{function}({argument})", ns)
            result = eval(operation, ns)
            return "ok", re.sub(
                r"dummy_index=-?\d+", "dummy_index=N", module.srepr(result)
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            if isinstance(error, NotImplementedError):
                return "err", type(error).__name__, str(error)
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_inherited_function_singularities",
            function,
            argument,
            operation,
        ),
        lambda: run(sympy),
    )
    # sinc(z)=sin(z)/z has a removable zero and Taylor jet
    # 1-z**2/6+O(z**4). Apply the regular outer function's Taylor jet
    # at 1; preserve the original unknown x, call, point and order.
    corrections = {
        ("x", "f.as_leading_term(x)"): "Integer(1)",
        ("x**2", "f.as_leading_term(x)"): "Integer(1)",
        ("1+x", "f.as_leading_term(x)"): "sin(1)",
        ("exp(x)", "f.as_leading_term(x)"): "sin(1)",
        ("x", "limit(f,x,0)"): "Integer(1)",
        ("x**2", "limit(f,x,0)"): "Integer(1)",
        ("x", "series(sin(f),x,0,3)"): "sin(1)-cos(1)*x**2/6+O(x**3)",
        ("x**2", "series(sin(f),x,0,3)"): "sin(1)+O(x**3)",
        ("x", "tan(f).nseries(x,0,3)"): "tan(1)-(1+tan(1)**2)*x**2/6+O(x**3)",
        ("x**2", "tan(f).nseries(x,0,3)"): "tan(1)+O(x**3)",
        ("x", "erfi(f).nseries(x,0,3)"): "erfi(1)-E*x**2/(3*sqrt(pi))+O(x**3)",
        ("x**2", "erfi(f).nseries(x,0,3)"): "erfi(1)+O(x**3)",
        # Bounded real-linear projection along the API's default positive
        # ray preserves the remainder; the caller's x remains unknown.
        ("x", "re(f).nseries(x,0,3)"): "1-x**2/6+O(x**3)",
        ("x**2", "re(f).nseries(x,0,3)"): "1+O(x**3)",
    }
    key = (argument, operation)
    if function == "sinc" and key in corrections:
        old_leading = {
            "1+x": "sinc(Add(Symbol('x'), Integer(1)))",
            "exp(x)": "sinc(exp(Symbol('x')))",
        }
        if operation == "f.as_leading_term(x)" and argument in old_leading:
            assert expected == ("ok", old_leading[argument])
        else:
            assert expected == (
                "err",
                "NotImplementedError",
                "sinc has no _eval_as_leading_term routine",
            )
        ns = public(sympy_bela)
        ns["x"] = sympy_bela.Symbol("x")
        expected = ("ok", sympy_bela.srepr(eval(corrections[key], ns).expand()))
    assert run(sympy_bela) == expected, (function, argument, operation)


@pytest.mark.parametrize("endpoint", [1, 2])
def test_lower_incomplete_gamma_pole_cancels_in_product(endpoint):
    s = sympy_bela
    x = s.Symbol("x", positive=True)
    value = (x * s.lowergamma(x, endpoint)).series(x, 0, 2)
    assert value.getO() == s.O(x**2, x)
    polynomial = value.removeO().expand()
    assert polynomial.subs(x, 0) == 1
    assert (polynomial.coeff(x) + s.EulerGamma - s.Ei(-endpoint)).simplify() == 0


@pytest.mark.parametrize("pole", [0, 1, 2, 5])
@pytest.mark.parametrize("endpoint", ["2", "I", "-1 + I", "a"])
def test_lower_incomplete_gamma_residue_at_each_pole(pole, endpoint):
    s = sympy_bela
    x = s.Symbol("x")
    value = s.limit(x * s.lowergamma(x - pole, s.S(endpoint)), x, 0)
    assert value == s.Rational((-1) ** pole, s.factorial(pole))
