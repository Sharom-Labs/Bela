"""EX storage must not bypass finite complex polynomial validation."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

COEFFICIENTS = [
    "oo*I",
    "-oo*I",
    "atan(I)",
    "atan(-I)",
    "acot(I)",
    "acot(-I)",
    "asin(oo)",
    "asin(-oo)",
    "sqrt(-oo)",
]


@pytest.mark.parametrize("coefficient", COEFFICIENTS)
@pytest.mark.parametrize("operation", ["apart({c}, x)", "integrate(({c})*x, x)"])
def test_original_nonfinite_complex_coefficients_reach_real_numeric_validation(
    coefficient, operation
):
    source = operation.format(c=coefficient)
    for module in [sympy, sympy_bela]:
        ns = public(module)
        ns["x"] = module.Symbol("x")
        with pytest.raises(TypeError, match="cannot create mpf from -?oo"):
            eval(source, ns)
    # Inference remains the adopted EX policy, rather than being reverted.
    ns = public(sympy_bela)
    domain, _ = sympy_bela.construct_domain([eval(coefficient, ns)])
    assert str(domain) == "EX"


@pytest.mark.parametrize(
    "coefficient", ["2+3*I", "-I/3", "Float('0.25')*I", "a", "sin(a)+cos(a)"]
)
def test_finite_and_formal_coefficients_keep_valid_polynomial_algorithms(coefficient):
    for module in [sympy, sympy_bela]:
        ns = public(module)
        x, a = module.symbols("x a")
        ns.update(x=x, a=a)
        c = eval(coefficient, ns)
        primitive = module.integrate(c * x, x)
        assert module.simplify(primitive.diff(x) - c * x) == 0
        rational = c * x / (x**2 - 1)
        result = module.apart(rational, x)
        assert module.simplify(result - rational) == 0


def test_infinite_imaginary_primitives_are_not_a_differentiation_certificate():
    for module in [sympy, sympy_bela]:
        x = module.Symbol("x")
        candidate = module.I * module.integrate(module.oo * x, x)
        assert candidate.diff(x) is module.nan
        assert candidate.diff(x) != module.oo * module.I * x
        # The separate real-infinity convention was not globally undone.
        assert module.integrate(module.oo * x, x).diff(x) == module.oo * x
