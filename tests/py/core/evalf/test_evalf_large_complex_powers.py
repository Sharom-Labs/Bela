"""A logarithmic complex power need not narrow its integer exponent."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import adopted_expected, load_adoptions

# Digits of a tiny imaginary part that SymPy rounds wrong.
DIGIT_ADOPTIONS = load_adoptions("evalf_digits_adoptions.json")


@pytest.mark.parametrize("parts", [(1, 1), (1, -1), (2, 1), (2, -1)])
@pytest.mark.parametrize(
    "exponent", [12, 2**31 + 1, 2**63 - 1, 2**63 + 1, 2**64 + 1, -12, -(2**64 + 1)]
)
@pytest.mark.parametrize("digits", [15, 30, 50])
def test_evalf_large_complex_powers(parts, exponent, digits, sympy_reference):
    def run(module):
        re, im = parts
        value = module.Pow(re + im * module.I, exponent, evaluate=False)
        try:
            return "ok", module.srepr(value.evalf(digits))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_evalf_large_complex_powers",
            parts,
            exponent,
            digits,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (parts, exponent, digits)


@pytest.mark.parametrize("argument", [2**31 + 1, 2**63 + 1, 2**64 + 1])
@pytest.mark.parametrize("exponent", [2, 3, 5, -3])
@pytest.mark.parametrize("digits", [15, 30])
def test_complex_power_backend_error_is_not_unsupported(
    argument, exponent, digits, sympy_reference
):
    def outcome(module):
        base = module.tan(module.assoc_legendre(module.E, 1, argument))
        value = module.Pow(base, exponent, evaluate=False)
        try:
            return "ok", module.srepr(value.evalf(digits))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    expected = sympy_reference.expected_value(
        (
            "test_complex_power_backend_error_is_not_unsupported",
            argument,
            exponent,
            digits,
        ),
        lambda: outcome(sympy),
    )
    source = (
        f"Pow(tan(assoc_legendre(E, 1, {argument})), {exponent}, evaluate=False)"
        f".evalf({digits})"
    )
    expected = adopted_expected(DIGIT_ADOPTIONS, source, list(expected))
    assert list(outcome(sympy_bela)) == expected


def test_series_repr_reports_numeric_ordering_overflow(sympy_reference):
    def outcome(module):
        x = module.Symbol("x")
        value = module.tan(module.assoc_legendre(module.E, 1, x + 2**64 + 1)).nseries(
            x, 0, 3
        )
        try:
            return "ok", module.srepr(value)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    expected = sympy_reference.expected_value(
        ("test_series_repr_reports_numeric_ordering_overflow",), lambda: outcome(sympy)
    )
    assert outcome(sympy_bela) == expected
