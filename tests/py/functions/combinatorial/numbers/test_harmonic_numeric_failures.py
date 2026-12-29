"""Harmonic numbers without a value: SymPy raises, bela has NaN or decides
nothing."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from numeric_failures import same_unless_numeric_failure


@pytest.mark.parametrize(
    "argument", ["zoo", "oo", "-oo", "nan", "0", "-1", "I", "Rational(1,2)"]
)
@pytest.mark.parametrize("order", ["1", "2", "zoo"])
@pytest.mark.parametrize(
    "operation",
    [
        "({e}).evalf()",
        "({e}).is_comparable",
        "Ne(0,{e})",
        "Le(0,{e})",
        "cos({e})",
    ],
)
def test_harmonic_numeric_failures(argument, order, operation):
    if argument == "nan" and order == "2":
        pytest.skip("SymPy harmonic(nan,2) numerical evaluation does not terminate")
    source = operation.format(e=f"harmonic({argument},{order})")

    def run(module):
        try:
            return module.srepr(eval(source, public(module)))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    expected = run(sympy)
    if (
        operation == "Ne(0,{e})"
        and (argument == "zoo" or order == "zoo")
        and expected == ("ValueError", "cannot convert to mpmath number")
    ):
        # The symbolic relation does not demand conversion to a backend float.
        # See constructors-give-wrong-values-at-exceptional-numbers.md.
        M = sympy_bela
        h = eval(f"harmonic({argument},{order})", public(M))
        assert h.func is M.harmonic
        expected = M.srepr(M.Ne(0, h, evaluate=False))
    assert same_unless_numeric_failure(
        run(sympy_bela), expected, evaluated="evalf" in operation
    )
