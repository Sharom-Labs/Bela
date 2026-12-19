"""A user subclass of Symbol with an `_eval_evalf` and an `is_<fact>`
class attribute, against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "x.evalf()",
    "(x + 1).evalf()",
    "atan2(x, y).evalf()",
    "sin(x).evalf()",
    "atan2(x, y)",
    "(x.is_extended_real, x.is_real, x.is_positive)",
]


def run(M, c):
    class A(M.Symbol):
        is_extended_real = True

        def _eval_evalf(self, prec):
            return M.Float(5.0)

    ns = public(M)
    ns.update(x=A("X"), y=A("Y"))
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return str(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


def test_sum_of_extended_reals_may_be_nan():
    # X = oo and Y = -oo are allowed: SymPy answers True.
    assert run(sympy_bela, "(x + y).is_extended_real") == "None"
    assert run(sympy_bela, "(x + 1).is_extended_real") == "True"
