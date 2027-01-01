"""Hurwitz zeta poles raise as in SymPy; an infinite argument for which the
series fails to converge has no number, which is no error."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from numeric_failures import same_unless_numeric_failure

# SymPy 1.14 gives zeta(s, oo) = 0 for every s; the value is the limit of
# a**(1 - s)/(s - 1): the pole at s = 1, -oo for real s < 1. Those cases are
# compared with SymPy on the correct value (docs/known-differences/
# constructors-give-wrong-values-at-exceptional-numbers.md).
AT_INFINITY = {
    "Float('1.0',5)": "zoo",
    "Float('1.0',60)": "zoo",
    "0": "-oo",
    "-1": "-oo",
}


@pytest.mark.parametrize(
    "degree", ["Float('1.0',5)", "Float('1.0',60)", "2", "Rational(7,3)", "0", "-1"]
)
@pytest.mark.parametrize(
    "argument", ["2", "Float('-0.0',5)", "Float('0.0',60)", "-oo", "oo", "zoo", "nan"]
)
@pytest.mark.parametrize("operation", ["({e}).evalf(15)", "Eq(0,{e})", "Le(0,{e})"])
def test_hurwitz_numeric_errors(degree, argument, operation):
    original = operation.format(e=f"zeta({degree},{argument})")
    source = original

    def run(module, text=None):
        ns = public(module)
        try:
            return module.srepr(eval(text or source, ns))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    if (
        operation.startswith("Le")
        and degree.startswith("Float")
        and argument in ("2", "-oo")
    ):
        # The evaluated oo may be a rounded value close to the pole, so the
        # comparison stays undecided where SymPy rejects it.
        assert run(sympy)[0] == "TypeError"
        assert run(sympy_bela, original).startswith("LessThan(Integer(0), zeta(")
        return
    if argument == "oo" and degree in AT_INFINITY:
        source = operation.format(e=AT_INFINITY[degree])
    if argument != "-oo":
        # At a finite argument this is a pole, not a missing number.
        assert run(sympy_bela, original) == run(sympy)
        return
    if operation == "({e}).evalf(15)" and run(sympy)[0] == "NoConvergence":
        assert run(sympy_bela, original).startswith("zeta(")
        return
    assert same_unless_numeric_failure(
        run(sympy_bela, original), run(sympy), evaluated="evalf" in operation
    )
