"""Code-printer parentheses must preserve modulo arithmetic, not just style."""

import math
import shutil

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.printing.jscode import jscode
from sympy_bela.sympy.printing.pycode import pycode

p, q = s.symbols("p q", positive=True, integer=True)
x = s.Symbol("x", real=True)


@pytest.mark.parametrize("printer", [s.ccode, s.cxxcode, jscode, pycode])
@pytest.mark.parametrize(
    "expression,expected",
    [
        (-2 * s.Mod(p, q), "-2*(p % q)"),
        (-x * s.Mod(p, q), "-x*(p % q)"),
        (-p / s.Mod(p, q), "-p/(p % q)"),
    ],
)
def test_negative_modulo_products(printer, expression, expected):
    assert printer(expression) == expected


@pytest.mark.parametrize("printer", [jscode, pycode])
def test_reciprocal_divisor(printer):
    a, b = s.symbols("a b", positive=True)
    assert printer(s.Mod(a, 1 / b)) == "a % (1/b)"


def test_reciprocal_divisor_of_an_integer():
    # From SymPy master's test_PythonCodePrinter.
    assert pycode(s.Mod(1, 1 / s.Symbol("x"))) == "1 % (1/x)"


@pytest.mark.parametrize("backend", ["math", "mpmath"])
def test_lambdified_negative_modulo_is_not_reassociated(backend):
    f = s.lambdify((p, q), -2 * s.Mod(p, q), backend)
    assert f(5, 3) == -4


@pytest.mark.parametrize("backend", ["math", "mpmath"])
def test_lambdified_reciprocal_modulo_is_not_reassociated(backend):
    a, b = s.symbols("a b", positive=True)
    f = s.lambdify((a, b), s.Mod(a, 1 / b), backend)
    assert f(1.125, 4) == 0.125


def test_sign_correcting_javascript_repeats_grouped_divisor():
    a, b = s.symbols("a b", real=True)
    assert jscode(s.Mod(a, 1 / b)) == "((a % (1/b)) + (1/b)) % (1/b)"


def test_python_code_executes_correctly():
    expression = -2 * s.Mod(p, q) - p / s.Mod(p, q)
    assert eval(pycode(expression), {"p": 5, "q": 3, "math": math}) == -6.5


def test_compiled_c_preserves_modulo_grouping():
    if not any(shutil.which(name) for name in ("cc", "clang", "gcc")):
        pytest.skip("no existing C compiler")
    from sympy.utilities._compilation import compile_run_strings

    product = s.ccode(-2 * s.Mod(p, q))
    quotient = s.ccode(-x / s.Mod(p, q))
    source = f"""#include <stdio.h>
int main(void) {{
    int p = 5, q = 3;
    double x = 5.0;
    printf("%.1f %.1f\\n", (double)({product}), {quotient});
    return 0;
}}
"""
    (stdout, stderr), info = compile_run_strings(
        [("modulo.c", source)], clean=True, compile_kwargs={"std": "c99"}
    )
    assert info["exit_status"] == 0, stderr
    assert list(map(float, stdout.split())) == [-4.0, -2.5]


def test_the_remainder_in_c_has_the_sign_of_the_divisor():
    a, b = s.symbols("a b")
    u, v = s.symbols("u v", positive=True)
    assert s.ccode(s.Mod(a, 3)) == "fmod(fmod(a, 3) + 3, 3)"
    assert s.cxxcode(s.Mod(a, b)) == "std::fmod(std::fmod(a, b) + b, b)"
    assert s.ccode(s.Mod(u, v)) == "fmod(u, v)"
    for top, bottom in [(-7.5, 3), (7.5, -3), (-7.5, -3), (7.5, 3)]:
        code = s.ccode(s.Mod(a, b))
        value = eval(code, {"fmod": math.fmod, "a": top, "b": bottom})
        assert value == top % bottom


@pytest.mark.parametrize(
    "expression",
    [
        "frac(u)**2",
        "2**frac(u)",
        "1/frac(u)",
        "sqrt(frac(u))",
        "1/sqrt(frac(u))",
        "frac(u)**frac(v)",
        "2*frac(u) + frac(v)**2",
        "v/frac(u)",
        "-frac(u)**(-3)",
    ],
)
@pytest.mark.parametrize("name", ["pycode", "lambdarepr"])
def test_fractional_part_in_python_code(expression, name):
    from sympy_bela.sympy.printing.lambdarepr import lambdarepr

    u, v = s.symbols("u v")
    expression = eval(expression, {**vars(s), "u": u, "v": v})
    code = {"pycode": pycode, "lambdarepr": lambdarepr}[name](expression)
    values = {"u": 1.75, "v": 2.5}
    got = eval(code, {"math": math, "sqrt": math.sqrt, **values})
    assert math.isclose(got, float(expression.subs({u: 1.75, v: 2.5})))
