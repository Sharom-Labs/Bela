"""Regular old-API rational integrals: all six untouched audit descriptors.

The fixture contains only caller inputs, never captured answers. Primary calls
use the original construction and operation wrappers. Exact Fraction jets are
independent of native differentiation and certify the stored Float values.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json
from fractions import Fraction

import pytest
import sympy_bela.sympy as s
from support.certificates.rational_function_certificate import (
    logarithmic_form,
    rational_form,
    rational_log_derivative,
)
from support.certificates.rational_integral_certificates import (
    dyadic,
    logarithmic_derivative,
    rational_jet,
)
from sympy_bela.sympy.integrals.rationaltools import ratint

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import apply

ORIGINALS = json.loads(
    (Path(__file__).parent / "data/regular_rational_originals.json").read_text()
)


@pytest.mark.parametrize("item", ORIGINALS, ids=lambda item: str(item["tsv_line"]))
def test_all_original_operations_with_independent_exact_certificates(item):
    case = item["case"]
    expression = build(case["desc"], s)
    # Untouched wrapper: integrates in x, even with other free parameters.
    primitive = apply(case["op"], expression, case["arg"], s)
    assert not primitive.has(s.Integral)
    x, y, z = s.symbols("x y z")
    p = s.Symbol("p", positive=True)
    q = s.Symbol("q", rational=True)
    c = s.Symbol("c", complex=True, finite=True)
    if item["tsv_line"] == 1826:
        interval = s.AccumBounds(-1, 1)
        assert expression == interval + 1 / x
        assert primitive == x * interval + s.log(x)
        # A family of ordinary primitives for every *constant* C in [-1,1].
        # This is a certificate only, not a change to the original operation.
        coefficient = s.Symbol("C")
        expression = expression.xreplace({interval: coefficient})
        primitive = primitive.xreplace({interval: coefficient})
    else:
        coefficient = s.Symbol("C")
    # Polynomial cross-multiplication proves the identity for generic free
    # parameters, not merely at the diagnostic points below. Poles remain
    # excluded by the original rational denominators/logarithm arguments.
    anchor = {
        1825: x / c + (1 - q) * s.log(p + 2 * x) / 2,
        1826: coefficient * x + s.log(x),
        1830: x**2 / 2 - (y + s.Float("3.14159")) * s.log(x),
        1837: -3 * x + (s.Float("1e-20") * s.Float("3.14159")) * z * s.log(x),
        1854: (s.log(x) - s.log(x + 1)) / (y + 1),
        1862: s.Float("3.14159", 60) * (s.log(x) - s.log(x + y)) / y,
    }[item["tsv_line"]]
    # Full primitive identity, not merely equal derivatives. Only rational
    # identities INSIDE the same log arguments are used: no branch-dependent
    # log splitting or dropping x-independent constants.
    assert logarithmic_form(primitive) == logarithmic_form(anchor)
    residual = rational_log_derivative(primitive, "x") - rational_form(expression)
    assert residual.is_zero()
    for point in [Fraction(1, 4), Fraction(3, 2), Fraction(7)]:
        for parameter in [Fraction(1, 3), Fraction(2), Fraction(5)]:
            values = {x: point, y: parameter, z: parameter, p: 3, q: 2, c: 2}
            values[coefficient] = parameter / 5
            actual = logarithmic_derivative(primitive, values, x)
            wanted = rational_jet(expression, values, x)[0]
            assert actual == wanted
    if item["tsv_line"] in (1854, 1862):
        assert {f._prec for f in primitive.atoms(s.Float)} == {203}
    if item["tsv_line"] == 1837:
        residue = primitive.coeff(s.log(x)) / z
        product = s.Float("1e-20") * s.Float("3.14159")
        assert dyadic(residue) == dyadic(product) != 0
        exact_product = dyadic(s.Float("1e-20")) * dyadic(s.Float("3.14159"))
        exponent = (
            exact_product.numerator.bit_length()
            - exact_product.denominator.bit_length()
        )
        if exact_product < Fraction(2) ** exponent:
            exponent -= 1
        ulp = Fraction(2) ** (exponent - product._prec + 1)
        # Fraction.__round__ is integer ties-to-even, without native math.
        assert dyadic(residue) == round(exact_product / ulp) * ulp


@pytest.mark.parametrize("precision", [5, 15, 30, 60])
@pytest.mark.parametrize("coefficient", ["0.5", "3.14159", "1e-20"])
@pytest.mark.parametrize("pole", [1, 3])
def test_two_regular_poles_preserve_float_scale_and_parameter(
    precision, coefficient, pole
):
    x, y = s.symbols("x y")
    scale = s.Float(coefficient, precision)
    expression = scale / (x * (x + pole * y))
    primitive = s.integrate(expression, x)
    assert not primitive.has(s.Integral)
    for parameter in [Fraction(1, 2), Fraction(2), Fraction(7)]:
        values = {x: Fraction(3, 2), y: parameter}
        actual = logarithmic_derivative(primitive, values, x)
        expected = rational_jet(expression, values, x)[0]
        # The general pole multiplier can require one reciprocal rounding.
        assert abs(actual - expected) <= abs(expected) * Fraction(4, 2**scale._prec)
    assert min(f._prec for f in primitive.atoms(s.Float)) >= scale._prec


@pytest.mark.parametrize("constant", [s.AccumBounds(-1, 1), s.AccumBounds(2, 5)])
def test_accepted_interval_constant_uses_linearity_not_field_inversion(constant):
    x = s.Symbol("x")
    assert s.integrate(constant + 1 / x, x) == constant * x + s.log(x)
    assert s.integrate(constant + x + 1 / x, x) == (constant * x + x**2 / 2 + s.log(x))


@pytest.mark.parametrize("precision", [5, 15, 30, 60])
def test_mixed_float_parameter_ring_and_field_are_reusable(precision):
    x, y = s.symbols("x y")
    a = s.Float("0.5", precision)
    for expression in [x - (y + a) / x, (y + a) / (x * (x + 1))]:
        primitive = ratint(expression, x)
        for parameter in [Fraction(1, 2), Fraction(2)]:
            values = {x: Fraction(3, 2), y: parameter}
            assert (
                logarithmic_derivative(primitive, values, x)
                == rational_jet(expression, values, x)[0]
            )


@pytest.mark.parametrize("precision", [5, 15, 30, 60])
def test_coalesced_poles_are_integrated_after_parameter_specialization(precision):
    x, y = s.symbols("x y")
    a = s.Float("3.14159", precision)
    expression = a / (x * (x + y))
    # Supplemental degenerate family, not a substitute for the generic
    # original. At y=0 the primitive is rational instead of two logarithms.
    specialized = expression.subs(y, 0)
    primitive = s.integrate(specialized, x)
    assert primitive == -a / x
    assert (
        rational_log_derivative(primitive, "x") - rational_form(specialized)
    ).is_zero()


@pytest.mark.parametrize("precision", [5, 15, 30, 60])
def test_laurent_polynomial_coefficients_do_not_round_reciprocals(precision):
    x, y, z = s.symbols("x y z")
    a = s.Float("3.14159", precision)
    expression = (y + a) / x + z / x**3 + x - a / x**4
    primitive = ratint(expression, x)
    # Division of the last coefficient by 3 is necessarily rounded. Its
    # exact error is isolated in x**-4; no error may leak into the residue
    # y+a, polynomial term or other rational coefficient.
    residual = rational_log_derivative(primitive, "x") - rational_form(expression)
    values = {x: Fraction(1), y: Fraction(2), z: Fraction(3)}
    error = (
        logarithmic_derivative(primitive, values, x)
        - rational_jet(expression, values, x)[0]
    )
    assert abs(error) <= Fraction(3, 2**a._prec)
    assert residual == error * rational_form(1 / x**4)


@pytest.mark.parametrize("precision", [5, 15, 30, 60])
@pytest.mark.parametrize("coefficient", ["0.1", "1e-20", "2e10"])
@pytest.mark.parametrize("operation", ["sum", "parameter", "polynomial", "ratint"])
def test_existing_float_solver_neighbors_have_exact_coefficient_certificates(
    precision, coefficient, operation
):
    x, z = s.symbols("x z")
    k = s.Symbol("k", integer=True)
    c = s.Float(coefficient, precision)
    expression = {
        "sum": z + c / x,
        "parameter": (k + x - c) / x,
        "polynomial": c - x**-2,
        "ratint": c - x**-2,
    }[operation]
    actual = (
        ratint(expression, x) if operation == "ratint" else s.integrate(expression, x)
    )
    assert (rational_log_derivative(actual, "x") - rational_form(expression)).is_zero()
