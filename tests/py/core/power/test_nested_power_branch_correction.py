"""Nested square-root branches retain floor's actual evaluation protocol."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome


@pytest.mark.parametrize(
    "base",
    [
        "lowergamma(nan,1)",
        "lowergamma(oo,1)",
        "legendre(nan,0)",
        "beta(2,-oo)",
        "x",
        'Symbol("r",real=True)',
        "1+I",
        "-1+I",
        "-2",
        "2",
        "I",
        "-I",
    ],
)
@pytest.mark.parametrize("inner", ["-1", "2", "3", "Rational(3,2)"])
@pytest.mark.parametrize("outer", ["Rational(1,2)", "Rational(3,2)"])
def test_nested_power_branch_correction(base, inner, outer, sympy_reference):
    source = f"(({base})**({inner}))**({outer})"

    def run(module):
        namespace = public(module)
        namespace["x"] = module.Symbol("x")
        try:
            return module.srepr(eval(source, namespace))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    if inner == "-1" and base in {
        "beta(2,-oo)",
        "lowergamma(nan,1)",
        "lowergamma(oo,1)",
        "legendre(nan,0)",
    }:
        # A held nonfinite special function has no known phase. Leave the
        # nesting intact instead of trying to take a floor of that phase.
        ns = public(sympy_bela)
        held = eval(f"Pow(1/({base}),{outer},evaluate=False)", ns)
        assert run(sympy_bela) == sympy_bela.srepr(held)
        return

    expected = sympy_reference.expected_value(
        (
            "test_nested_power_branch_correction",
            base,
            inner,
            outer,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected


@pytest.mark.parametrize(
    "source",
    [
        "sqrt((cos(1)**2 + sin(1)**2 - 1)**(3 + I))",
        "((cos(1)**2 + sin(1)**2 - 1)**(2 + I))**Rational(1, 3)",
    ],
)
def test_power_of_unevaluated_zero_base(source, sympy_reference):
    def run(M):
        try:
            return M.srepr(eval(source, public(M)))
        except Exception as e:  # noqa: BLE001 - compare the error
            return f"ERR {type(e).__name__}: {e}"

    expected = expected_outcome(sympy_reference, source, lambda: run(sympy))
    assert run(sympy_bela) == expected
