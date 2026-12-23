"""cancel(f) whose numerator and denominator both expand to numbers fails
parallel_poly_from_expr (no generators) and returns f.expand() of the
factor_terms form, so a 0/0 quotient is nan (not 0); heurisch then raises
PolynomialError on its nan coefficient, and integrate stays unevaluated:
against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import assert_same_or_as_good, plain_integral
from module_namespace import public

CASES = [
    "cancel(z*(x - sqrt(x**2))*(x + sqrt(x**2))/((y - sqrt(y**2))*(y + sqrt(y**2))))",
    "cancel(LambertW(x)*(x - sqrt(x**2))*(x + sqrt(x**2))/((y - sqrt(y**2))*(y + sqrt(y**2))*(LambertW(x) + 1)))",
    "cancel(LambertW((x + p)*(tan(1) + p/y)).subs(p, -x/2 - y*tan(1)/2 - sqrt((x - y*tan(1))**2)/2).diff(x))",
    "cancel((x - sqrt(x**2))*(x + sqrt(x**2)))",
    "cancel(3/((y - sqrt(y**2))*(y + sqrt(y**2))))",
    "cancel((x - sqrt(x**2))*(x + sqrt(x**2))/(2*x))",
    # fuzz findings (wave 3): heurisch_wrapper's per-solution heurisch
    "integrate(LambertW((x + p)*(tan(1) + p/y)), x)",
    "integrate(LambertW((x + p)*(tan(Rational(-1, 2)) + p/y)), x)",
]


@pytest.mark.parametrize("source", CASES)
def test_cancel_without_generators(source, sympy_reference):
    def names(module):
        ns = public(module)
        ns.update(zip("xyz", module.symbols("x y z")))
        ns["p"] = module.Symbol("p", positive=True)
        return ns

    def outcome(module):
        try:
            return "ok", module.srepr(eval(source, names(module)))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        ("test_cancel_without_generators", source),
        lambda: outcome(sympy),
    )
    integral = plain_integral(source, names(sympy_bela))
    if integral:
        assert_same_or_as_good(*integral, outcome(sympy_bela), expected)
    else:
        assert outcome(sympy_bela) == expected
