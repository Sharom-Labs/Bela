"""Nonfinite compatibility lifting is not a field for already-opaque EX."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "kind", ["Matrix", "ImmutableMatrix", "SparseMatrix", "ImmutableSparseMatrix"]
)
@pytest.mark.parametrize("multiple", [False, True])
def test_original_opaque_ex_spectral_error_is_not_replaced_by_nan_roots(kind, multiple):
    for module in [sympy, sympy_bela]:
        x = module.Symbol("x")
        matrix = getattr(module, kind)([[x, 0, 1], [-1, 0, 0**x], [0, module.oo, 1]])
        polynomial = matrix.charpoly()
        assert str(polynomial.domain) == "EX"
        # Berkowitz's actual stored leading coefficients are already NaN.
        # Lifting them cannot certify a degree-three spectral problem.
        assert polynomial.all_coeffs()[:2] == [module.nan, module.nan]
        with pytest.raises(TypeError, match="Invalid NaN comparison"):
            matrix.eigenvals(multiple=multiple)
        with pytest.raises(TypeError, match="Invalid NaN comparison"):
            module.roots(polynomial)


@pytest.mark.parametrize("value", [1, 2, 3])
def test_finite_specializations_remain_ordinary_certified_spectral_problems(value):
    x = sympy_bela.Symbol("x")
    matrix = sympy_bela.Matrix([[x, 0, 1], [-1, 0, 0**x], [0, sympy_bela.oo, 1]])
    # Specialize BEFORE taking the characteristic polynomial: 0*oo=nan
    # cannot legitimately be cancelled by specializing a collapsed charpoly.
    finite = matrix.subs({x: value, sympy_bela.oo: -value * (value + 1)})
    lam = sympy_bela.Symbol("lambda")
    polynomial = finite.charpoly(lam).as_expr()
    expected = (lam - value - 1) * (lam**2 + value)
    assert polynomial.expand() == expected.expand()
    roots = {
        sympy_bela.Integer(value + 1): 1,
        sympy_bela.I * sympy_bela.sqrt(value): 1,
        -sympy_bela.I * sympy_bela.sqrt(value): 1,
    }
    assert finite.eigenvals() == roots
    for root in roots:
        assert polynomial.subs(lam, root).expand() == 0
