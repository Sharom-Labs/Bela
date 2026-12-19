"""Do not round independent symbolic constants through RR parameter fields."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.integrals.risch import risch_integrate


@pytest.mark.parametrize("precision", [5, 15, 30, 60])
@pytest.mark.parametrize("text", ["0.1", "1e-20"])
@pytest.mark.parametrize(
    "operation", ["integrate", "doit", "risch_flag", "risch_direct", "risch_separate"]
)
def test_original_constant_is_retained(precision, text, operation):
    x, y, z = s.symbols("x y z")
    a = s.Float(text, precision)
    constant = 1 / ((z + a) * (z + y))
    expression = constant / (x * s.log(x))
    if operation == "integrate":
        actual = s.integrate(expression, x)
    elif operation == "doit":
        actual = s.Integral(expression, x).doit()
    elif operation == "risch_flag":
        actual = s.integrate(expression, x, risch=True)
    elif operation == "risch_direct":
        actual = risch_integrate(expression, x)
    else:
        actual, remainder = risch_integrate(expression, x, separate_integral=True)
        assert remainder == 0
    # Independent logarithmic-derivative identity: d(log(log(x)))/dx
    # is 1/(x*log(x)). No product or square of a is needed anywhere.
    assert actual == constant * s.log(s.log(x))


@pytest.mark.parametrize("operation", [s.integrate, risch_integrate])
@pytest.mark.parametrize(
    "assumptions", [{"positive": True}, {"integer": True, "nonnegative": True}]
)
def test_mixed_risch_sum_keeps_exact_log_coefficient(operation, assumptions):
    x = s.Symbol("x", positive=True)
    m = s.Symbol("m", **assumptions)
    exponent = s.Float("-0.2")
    f = s.sin(x) + (s.I + s.pi / x) * m**exponent
    primitive = operation(f, x)
    # At m=1 the sine primitive is entire and contributes no log term.
    # The residue is pi, not any dyadic approximation of pi.
    assert primitive.subs(m, 1).expand().coeff(s.log(x)) == s.pi
    assert primitive.atoms(s.Float) == {exponent}
