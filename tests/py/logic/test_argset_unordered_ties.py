"""And/Or/Xor/Equivalent args are `ordered(self._argset)`: arguments whose
sort keys are unordered (`Integer(0)` vs `Float(0.0)`) keep the frozenset's
iteration order, not the order they were given in."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Equivalent(Ne(Float('0.0', 60), x**2), y, Ne(0, polygamma(x, Float('3.14159', 30))))",
    "Equivalent(Ne(0, polygamma(x, Float('3.14159', 30))), Ne(Float('0.0', 60), x**2))",
    "Or(Ne(Float('0.0', 60), x**2), Ne(0, polygamma(x, Float('3.14159', 30))))",
    "And(Ne(Float('0.0', 60), x**2), y, Ne(0, polygamma(x, Float('3.14159', 30))))",
    "Xor(Ne(Float('0.0'), x**2), Ne(0, sin(x)), y)",
    "Or(Eq(Float('1.0'), x**2), Eq(1, cos(x)), z)",
    "Equivalent(Eq(Float('1.0'), x**2), Eq(1, cos(x)), z, y)",
    "ITE(Equivalent(Ne(sqrt(Float('-0.0', 60)), x**2), y, Ne(-Integer(0), polygamma(x, Float('3.14159', 30)))), true, Xor(Gt(x, Rational(7, 6)), Gt(y, y**2)))",
]


@pytest.mark.parametrize("source", CASES)
def test_argset_unordered_ties(source, sympy_reference):
    def run(module):
        ns = public(module)
        for name in "xyz":
            ns[name] = module.Symbol(name)
        try:
            e = eval(source, ns)
            return "ok", module.srepr(e), [module.srepr(a) for a in e.args]
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        ("test_argset_unordered_ties", source), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected, source
