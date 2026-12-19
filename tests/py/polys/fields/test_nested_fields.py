"""Elements of fraction fields over fraction fields and polynomial rings
(``K(a, b)(x)``, ``K[a, b](x)``) from elements of their ground domains,
against SymPy's."""

import pytest
from compat_imports import import_compat

CASES = [
    "F2(F3(a + b))",
    "F2(F3(a*b - 3)).numer.coeffs()",
    "F4(F1(a + b))",
    "F4(F1(a**2 - b)).denom",
    "F2(F3(a)/F3(b))",
    "F4(F1(a)/F1(b))",
    "F2(x*F3(a + 1))",
]


def run(name, src):
    M = import_compat(name)
    a, b, x = M.symbols("a b x")
    F1 = M.ZZ.frac_field(a, b)
    F3 = M.ZZ.poly_ring(a, b)
    ns = {"a": a, "b": b, "x": x, "F1": F1, "F3": F3}
    ns.update(F2=F1.frac_field(x), F4=F3.frac_field(x))
    try:
        return str(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ("error", type(e).__name__)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run("sympy_bela", src) == run("sympy", src)
