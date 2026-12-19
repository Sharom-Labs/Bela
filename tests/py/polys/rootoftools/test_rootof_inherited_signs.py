"""ComplexRootOf inherits Expr's numerical extended-sign handlers."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "polynomial,index",
    [
        *[("33*x**4+132*x**3+180*x**2+96*x+16", i) for i in range(4)],
        *[("x**3-x+1", i) for i in range(3)],
        *[("x**3-2", i) for i in range(3)],
        *[("x**2+1", i) for i in range(2)],
    ],
)
def test_rootof_inherited_signs(polynomial, index, sympy_reference):
    def run(module):
        env = public(module)
        env["x"] = module.Symbol("x")
        value = module.CRootOf(eval(polynomial, env), index)
        return tuple(
            getattr(value, "is_" + key)
            for key in [
                "positive",
                "negative",
                "nonpositive",
                "nonnegative",
                "extended_positive",
                "extended_negative",
            ]
        )

    expected = sympy_reference.expected_value(
        (
            "test_rootof_inherited_signs",
            polynomial,
            index,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (polynomial, index)


@pytest.mark.parametrize("degree", range(2, 9))
def test_monotonic_legendre_sign(degree, sympy_reference):
    def run(module):
        p = module.Symbol("p", positive=True)
        value = module.legendre(degree, p + 1)
        return value.is_positive, module.srepr(-module.oo * value * module.Symbol("x"))

    expected = sympy_reference.expected_value(
        (
            "test_monotonic_legendre_sign",
            degree,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, degree


@pytest.mark.parametrize("order", [3, 7, 8])
def test_falling_factorial_equality_sign_proof(order, sympy_reference):
    def run(module):
        p = module.Symbol("p", positive=True)
        return module.srepr(module.Eq(module.ff(p, -order), module.pi))

    expected = sympy_reference.expected_value(
        (
            "test_falling_factorial_equality_sign_proof",
            order,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, order
