"""Sum.is_convergent, Sum.is_absolutely_convergent and
Product.is_convergent, each test of SymPy's sequence (divergence, p-series,
log comparison, limit comparison, ratio, Raabe, root, alternating,
integral, Dirichlet, bounded times convergent) and its errors: against
SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Sum(1/(n**2 - 1), (n, -oo, oo)).is_convergent()",
    "Sum(Piecewise((n**(-2), n <= 1), (n**2, n > 1)), (n, 1, oo)).is_convergent()",
    "Sum(x**n, (n, 1, oo)).is_convergent()",
    "Sum(1/n, (n, 1, 5)).is_convergent()",
    "Product(exp(-n**2), (n, 1, oo)).is_convergent()",
    "Product(cos(pi/n), (n, 1, oo)).is_convergent()",
]


def run(M, src):
    ns = public(M)
    ns.update(n=M.Symbol("n", integer=True), x=M.Symbol("x"))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_convergence(src):
    actual = run(sympy_bela, src)
    if src == "Product(cos(pi/n), (n, 1, oo)).is_convergent()":
        assert actual == "false"  # the exact factor at n = 2 is zero
        return
    reference = run(sympy, src)
    if src == "Sum(1/(n**2 - 1), (n, -oo, oo)).is_convergent()":
        # Exact poles at -1 and 1, not a mere disagreement about the tail.
        assert reference == "true"
        assert actual == "false"
    else:
        assert actual == reference


@pytest.mark.parametrize("a", [1, 2, 5])
def test_wallis_tail_converges_to_nonzero(a):
    k = sympy_bela.Symbol("k", integer=True)
    assert (
        sympy_bela.Product(4 * k**2 / (4 * k**2 - 1), (k, a, sympy_bela.oo)).is_convergent()
        is sympy_bela.true
    )


def test_zero_factor_distinguishes_the_tail_from_the_whole_product():
    k = sympy_bela.Symbol("k", integer=True)
    assert sympy_bela.Product(1 - 1 / k**2, (k, 1, sympy_bela.oo)).is_convergent() is sympy_bela.false
    assert sympy_bela.Product(1 - 1 / k**2, (k, 2, sympy_bela.oo)).is_convergent() is sympy_bela.true


@pytest.mark.parametrize(
    "shift, amplitude", [(0, sympy_bela.S.One), (5, sympy_bela.Rational(3, 2))]
)
def test_cosine_product_zero_in_the_range_but_not_in_the_tail(shift, amplitude):
    n = sympy_bela.Symbol("n", integer=True)
    f = sympy_bela.cos(amplitude * sympy_bela.pi / (n - shift))
    # The factor at z is cos(pi/2). Beyond z, all factors are positive
    # and their deviations from 1 are summably bounded by a square.
    z = shift + 2 * amplitude
    assert sympy_bela.Product(f, (n, z - 1, sympy_bela.oo)).is_convergent() is sympy_bela.false
    assert sympy_bela.Product(f, (n, z + 1, sympy_bela.oo)).is_convergent() is sympy_bela.true


@pytest.mark.parametrize("method", ["is_convergent", "is_absolutely_convergent"])
def test_included_pole_defeats_an_eventual_power_bound(method):
    k = sympy_bela.Symbol("k", integer=True)
    f = 1 / (k - 5) ** 4
    assert getattr(sympy_bela.Sum(f, (k, 4, sympy_bela.oo)), method)() is sympy_bela.false
    assert getattr(sympy_bela.Sum(f, (k, 6, sympy_bela.oo)), method)() is sympy_bela.true
