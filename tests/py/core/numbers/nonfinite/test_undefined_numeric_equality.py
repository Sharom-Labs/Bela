"""Undefined numerical differences cannot certify nonconstant functions."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("function", ["besselj", "bessely"])
@pytest.mark.parametrize("operation", ["equals", "is_constant", "solve"])
def test_undefined_bessel_samples_preserve_numerical_evaluation_errors(
    function, operation
):
    for module in [sympy, sympy_bela]:
        f = getattr(module, function)
        x = module.Symbol("x")
        r = module.Symbol("r", real=True)
        with pytest.raises(ValueError):
            if operation == "equals":
                f(module.zoo, 1).equals(f(module.nan, 1))
            elif operation == "is_constant":
                f(r / 0, 1).is_constant()
            else:
                module.solve(f(r / 0, 1), x)


@pytest.mark.parametrize("module", [sympy, sympy_bela])
def test_finite_equality_and_atomic_nan_contracts_are_unchanged(module):
    assert module.sqrt(2).equals(module.sqrt(3)) is False
    assert (module.Rational(1, 3) + module.Rational(1, 6)).equals(module.S.Half)
    assert module.nan.equals(0) is False
