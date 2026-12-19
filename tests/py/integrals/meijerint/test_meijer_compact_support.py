"""Meijer G functions with compact support (p == q, delta <= 0) at a
numeric argument: the expansion at zero for |z| < 1, the one at infinity
for |z| > 1 (so definite Heaviside integrals evaluate), and the G kept
otherwise: against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from module_namespace import public

CASES = [
    "hyperexpand(meijerg([], [1], [-1], [], S(1)/2))",
    "hyperexpand(meijerg([], [1], [-1], [], 3))",
    "hyperexpand(meijerg([], [1], [-1], [], 1))",
    "hyperexpand(meijerg([], [1], [-1], [], z))",
    "hyperexpand(meijerg([], [2], [0], [], S(1)/3))",
    "integrate(Heaviside(1 - p)**2, p)",
    "integrate(Heaviside(x - 1), (x, 0, 2))",
    "integrate(Heaviside(x - 3), (x, 0, 5))",
    "integrate(x*Heaviside(2 - x), (x, 0, 5))",
    "integrate(DiracDelta(x - y)*DiracDelta(y - z)*Heaviside(1 - x), (x, 0, 1), (y, 0, 1), (z, 0, 1))",
]


def run(M, src):
    ns = public(M)
    x, y, z = M.symbols("x y z")
    ns.update(x=x, y=y, z=z, p=M.Symbol("p", positive=True))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_meijer_compact_support(src):
    expected, actual = run(sympy, src), run(sympy_bela, src)
    # docs/known-differences/definite-integrals-jump-between-the-ends.md: a step is
    # integrated without a Meijer G function.
    expected = verified_sympy_bugs.replaced(
        ("test_meijer_compact_support", src), expected, actual
    )
    assert actual == expected
