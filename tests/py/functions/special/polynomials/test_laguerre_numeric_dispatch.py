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
