"""``Derivative.doit_numerically`` at real, complex, exact and bad points
and at two working precisions, against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from reference_outcome import expected_outcome

DOIT_NUMERICALLY = [
    "Derivative(sin(x), x).doit_numerically(Float('0.3'))",
    "Derivative(sin(x), x).doit_numerically(Float('0.3') + Float('0.7')*I)",
    "Derivative(exp(x)*x**2, x).doit_numerically(2)",
    "Derivative(log(x), x).doit_numerically(Rational(1, 3))",
    "Derivative(sqrt(x), x).doit_numerically(Float(-0.5))",
    "Derivative(3*x, x).doit_numerically(Float(1))",
    "Derivative(x**3, x).doit_numerically(Float('1.5', 30))",
    "Derivative(sin(x) + y, x).doit_numerically(Float(1))",
    "Derivative(sin(x), x, 2).doit_numerically(Float(1))",
    "Derivative(sin(x), x).doit_numerically(object()).__name__",
    "Derivative(sin(x), x).doit_numerically(0.25)",
]


def doit_numerically(M, src):
    import mpmath

    ns = {k: getattr(M, k) for k in ("Derivative", "sin", "exp", "log", "sqrt")}
    ns.update({k: getattr(M, k) for k in ("Float", "Rational", "I")})
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"))
    out = []
    for prec in (53, 100):
        with mpmath.workprec(prec):
            try:
                out.append(M.srepr(eval(src, ns)))
            except Exception as e:  # noqa: BLE001 - compare the error
                out.append(f"ERR {type(e).__name__}: {e}")
    return repr(out)


@pytest.mark.parametrize("src", DOIT_NUMERICALLY)
def test_doit_numerically_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(
        sympy_reference, src, lambda: doit_numerically(sympy, src)
    )
    assert doit_numerically(sympy_bela, src) == expected
