"""Laguerre's numeric fallback calls mpmath with SymPy's two arguments, but
a failure at a nonfinite argument is no error."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from numeric_failures import same_unless_numeric_failure


@pytest.mark.parametrize(
    "degree",
    [
        "Float('1.0',5)",
        "Float('2e10',30)",
        "Float('-1.0')",
        "Float('0.0')",
        "Float('0.5')",
        "EulerGamma",
        "2",
        "n",
    ],
)
@pytest.mark.parametrize(
    "argument", ["0", "1", "Float('0.5',30)", "x", "oo", "-oo", "nan", "zoo"]
)
@pytest.mark.parametrize(
    "operation", ["{e}", "({e}).evalf()", "Eq(0,{e})", "({e}).subs(x,0)"]
)
def test_laguerre_numeric_dispatch(degree, argument, operation):
    source = operation.format(e=f"laguerre({degree},{argument})")

    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), n=module.Symbol("n"))
        try:
            return module.srepr(eval(source, ns))
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    ours, theirs = run(sympy_bela), run(sympy)
    if argument in ("oo", "-oo", "nan"):
        assert same_unless_numeric_failure(ours, theirs, evaluated="evalf" in operation)
    else:
        assert ours == theirs


def test_expand_a_power_with_a_laguerre_factor():
    s = sympy_bela
    x, y = s.symbols("x y")
    expanded = s.expand((s.laguerre(1.0, 0) * x) ** y)
    # L_1(0) = 1, so this is just x**y on the principal branch.
    assert expanded.subs({x: -4, y: s.S.Half}).evalf() == (2 * s.I).evalf()


def test_laguerre_at_nonzero_float_arguments():
    s = sympy_bela
    z = s.Rational(1, 4)
    # L_2(z) = 1 - 2*z + z**2/2, and L_{-1}(z) = exp(z).
    assert s.laguerre(2.0, z).evalf() == (1 - 2 * z + z**2 / 2).evalf()
    assert abs(s.laguerre(-1.0, z).evalf(30) - s.exp(z).evalf(30)) < s.Float("1e-28")
