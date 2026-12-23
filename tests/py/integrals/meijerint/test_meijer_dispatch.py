"""integrate() moves past meijerint_indefinite to manualintegrate where
SymPy's Meijer-G method provably fails (no lookup-table formula and no
recursive Mellin transform), and stays with Meijer G where it succeeds:
against SymPy."""

import json
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from integral_answers import assert_same_or_as_good
from module_namespace import public

CASES = [
    "1/sqrt(1 - exp(2*x))",
    "sech(x)",
    "Derivative(f(x), x)",
    "x/log(x)",
    "log(log(x))/x**2",
    "exp(x)*sqrt(1 + exp(2*x))",
    "x*sec(x)*tan(x)",
    "cos(3*x)/(5 - 4*cos(x))",
    "(exp(-x) - exp(-2*x))/x",
    "exp(-x**2)",
    "x*exp(-x**2)*erf(x)",
    "besselj(1, x)",
    "Heaviside(x)",
    "Heaviside(3*x)",
    "Heaviside(x**2)",
    "Heaviside(2*x + 3)",
    "exp_polar(x)",
    "x**x",
    "x**(1/x)",
    "x**(2*x)",
    # no formula of SymPy's table matches (decided with SymPy's matching)
    "sqrt(x + sqrt(x))",
    "1/sqrt(3*x**2 + 4*x + 5)",
    "sqrt(-x**2 + 8*x + 48)",
    "(sqrt(x) - x**3)/x**Rational(1, 3)",
    "sqrt(log(1/x))",
    "1/(x*log(x)*log(log(x)))",
    "log(log(x))",
    "Abs(x - 1)**2",
    "sqrt(x**Rational(5, 3))",
    # formulas of SymPy's table the native rewrite doesn't cover
    "log(1 - x)/x",
    # Slater's colliding poles at a polar argument (residues at a Dummy z)
    "1/(x*sqrt(1 - x**2))",
    "Ei(x)",
    "log(x)**2*Heaviside(1 - x)",
    "Abs(x)",
    # the Risch algorithm's ValueError for a noncommutative integrand
    "B*x",
    "A/x",
    "A + x",
    "A*B",
]


def integrand(M, src):
    ns = public(M)
    x = M.Symbol("x")
    ns.update(
        x=x,
        f=M.Function("f"),
        A=M.Symbol("A", commutative=False),
        B=M.Symbol("B", commutative=False),
    )
    return eval(src, ns), x


def run(M, src):
    try:
        return M.srepr(M.integrate(*integrand(M, src)))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_meijer_dispatch(src, sympy_reference):
    case = src
    expected = sympy_reference.expected(case, lambda: run(sympy, src))
    if src == "cos(3*x)/(5 - 4*cos(x))":
        # The continuity repair keeps real floor steps out of indefinite forms.
        # Preserve the old reference exactly; the want is independently obtained
        # from 1.14 Integral.doit(final=False), not by rewriting native output.
        reviewed = json.loads(
            (
                Path(__file__).parent.parent
                / "data"
                / "atan_continuity_dispatch_expectations.json"
            ).read_text()
        )
        assert reviewed["input"] == src
        assert expected == reviewed["reference_14"]
        expected = reviewed["principal_14"]
    actual = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, src))
    expected = verified_sympy_bugs.replaced(
        ("test_meijer_dispatch", src), expected, actual, integrand(sympy_bela, src)
    )
    assert_same_or_as_good(*integrand(sympy_bela, src), actual, expected)
