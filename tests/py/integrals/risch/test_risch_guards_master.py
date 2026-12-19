"""Master #30180: precise unsupported differential-tower diagnostics."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.integrals.prde import (
    is_deriv_k,
    is_log_deriv_k_t_radical,
    prde_special_denom,
)
from sympy_bela.sympy.integrals.rde import bound_degree, special_denom
from sympy_bela.sympy.integrals.risch import DifferentialExtension


@pytest.mark.parametrize("nonlog", [False, True])
def test_structure_theorem_primitive_indices(nonlog):
    x, t1, t2 = S.symbols("x t1 t2")
    top = 1 / (x**2 + 1) if nonlog else t2
    de = DifferentialExtension(
        extension={
            "D": [S.Poly(1, x), S.Poly(1 / x, t1), S.Poly(top, t2)],
            "exts": [None, "log"],
            "extargs": [None, x],
        }
    )
    expected = (
        "Real version of the structure theorems with hypertangent support is not yet implemented."
        if nonlog
        else "Nonelementary extensions not supported in the structure theorems."
    )
    for method in (is_deriv_k, is_log_deriv_k_t_radical):
        with pytest.raises(NotImplementedError) as caught:
            method(S.Poly(t2, t2), S.Poly(1, t2), de)
        assert str(caught.value) == expected


@pytest.mark.parametrize(
    "function",
    [
        "sin",
        "cos",
        "tan",
        "cot",
        "sinh",
        "cosh",
        "tanh",
        "coth",
        "asin",
        "acos",
        "atan",
        "acot",
    ],
)
def test_trigonometric_hyperbolic_extension_guard(function):
    x = S.Symbol("x")
    with pytest.raises(NotImplementedError) as caught:
        DifferentialExtension(getattr(S, function)(x), x)
    assert str(caught.value) == (
        "Trigonometric and hyperbolic extensions are not supported (yet!).  "
        "Try rewriting in terms of exp and log, or using rewrite_complex=True."
    )


@pytest.mark.parametrize("case", ["other_linear", "other_nonlinear"])
def test_unsupported_special_cases(case):
    x, t = S.symbols("x t")
    de = DifferentialExtension(extension={"D": [S.Poly(1, x), S.Poly(t + 1, t)]})
    one = S.Poly(1, t)
    for method, args in [
        (special_denom, (one, one, one, one, one, de)),
        (prde_special_denom, (one, one, one, [(one, one)], de)),
    ]:
        with pytest.raises(NotImplementedError) as caught:
            method(*args, case=case)
        assert (
            str(caught.value)
            == f"The {case} case is not implemented in {method.__name__}()."
        )
    if case == "other_linear":
        with pytest.raises(NotImplementedError) as caught:
            bound_degree(one, one, one, de, case=case)
        assert (
            str(caught.value)
            == "The other_linear case is not implemented in bound_degree()."
        )
