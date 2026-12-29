"""A special function's numeric argument checks escape _eval_evalf at finite
arguments. At nonfinite ones bela has NaN."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from numeric_failures import same_unless_numeric_failure


@pytest.mark.parametrize(
    "expression",
    [
        "lowergamma(0,-1)",
        "lowergamma(0,1)",
        "uppergamma(nan,1)",
        "uppergamma(I,zoo)",
        "lowergamma(zoo,1)",
        "bessely(Float('2e10'),1)",
        "besselk(Float('2e10'),1)",
        "bessely(0,1)",
        "besselk(0,1)",
    ],
)
@pytest.mark.parametrize("operation", ["({e}).evalf()", "Eq(0,{e})", "cos({e})"])
def test_special_numeric_failures(expression, operation):
    source = operation.format(e=expression)

    def run(module):
        try:
            return module.srepr(eval(source, public(module)))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    if source in (
        "Eq(0,lowergamma(0,-1))",
        "({e}).evalf()".format(e="lowergamma(0,-1)"),
    ):
        # There is a pole, for which SymPy raises a ValueError.
        assert "lowergamma(Integer(0), Integer(-1))" in run(sympy_bela)
        return
    if source == "Eq(0,lowergamma(0,1))":
        # The evaluated oo may be a rounded finite value, so the equation
        # stays undecided where SymPy decides it.
        assert (
            run(sympy_bela)
            == "Equality(Integer(0), lowergamma(Integer(0), Integer(1)))"
        )
        return
    if operation == "Eq(0,{e})" and expression in {
        "lowergamma(zoo,1)",
        "uppergamma(I,zoo)",
        "uppergamma(nan,1)",
    }:
        M = sympy_bela
        h = eval(expression, public(M))
        assert run(M) == M.srepr(M.Eq(0, h, evaluate=False))
        return
    if "zoo" in expression or "nan" in expression:
        assert same_unless_numeric_failure(
            run(sympy_bela), run(sympy), evaluated="evalf" in operation
        )
        return
    assert run(sympy_bela) == run(sympy)
