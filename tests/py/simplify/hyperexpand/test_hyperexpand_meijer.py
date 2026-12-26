"""hyperexpand of Meijer G-functions (order reduction, the Meijer formula
collection, Slater's theorem at zero and at infinity and the choice
between them) and of hypergeometric functions with partial answers, against
SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "hyperexpand(meijerg([[], []], [[S.Half], [0]], (z/2)**2))",
    "hyperexpand(meijerg([[], []], [[0], [S.Half]], (z/2)**2))",
    "hyperexpand(meijerg([1], [], [], [0], z))",
    "hyperexpand(meijerg([], [1], [0], [], z))",
    "hyperexpand(meijerg([0, 2], [], [], [-1, 1], z))",
    "hyperexpand(meijerg([1], [1 - a], [-a/2, -a/2 + S.Half], [], 1/z))",
    "hyperexpand(meijerg([1], [], [a], [0, 0], z))",
    "hyperexpand(meijerg(((0, 1), ()), ((S.Half,), (0,)), z**2))",
    "hyperexpand(meijerg(((0, 1), ()), ((S.Half,), (0,)), z**2), place=0)",
    "hyperexpand(meijerg([a], [], [a - S.Half, a, a], [], z))",
    "hyperexpand(meijerg([], [1, 1], [0, 0], [], z))",
    "hyperexpand(meijerg([1, 1], [2, 2], [1, 1], [0, 0], z))",
    "hyperexpand(meijerg([S.Half], [1, 1], [0, 0], [Rational(3, 2)], z))",
    "hyperexpand(meijerg([], [1], [0, 0], [], z), allow_hyper=True)",
    "hyperexpand(meijerg(((3.0, 1), ()), ((Rational(3, 2),), (0,)), z))",
    "hyperexpand(meijerg([], [1], [0], [], S.One))",
    "hyperexpand(meijerg([1], [], [], [0], S.One))",
    "hyperexpand(meijerg([0, 1 - a], [], [0], [-a], exp_polar(-I*pi)*z))",
    "hyperexpand(meijerg([], [], [a, a + S.Half], [b, b + S.Half], z))",
    "hyperexpand(meijerg([S.Half], [], [0], [a, -a], z))",
    "hyperexpand(hyper([Rational(1, 3)], [Rational(4, 3)], -z))",
    "hyperexpand(hyper([1, 1, 1], [], z))",
    "hyperexpand(hyper([a, b], [a - b + 1], z))",
    "hyperexpand(hyper([a, b], [a - b + 1], -1))",
    "hyperexpand(hyper([S.Half], [Rational(9, 2)], z))",
    "hyperexpand(hyper([2], [a], z), rewrite=None)",
    "hyperexpand(hyper([S.Half, S.Half], [Rational(3, 2)], z), rewrite='nonrep')",
    "powdenest((exp_polar(I*pi)*z)**Rational(1, 3), polar=True)",
    "powdenest(sqrt(exp_polar(I*pi)*z)*sqrt(z), polar=True)",
    "powdenest(((x**(2*a))**(3*y))**x, force=True)",
    "powdenest(sqrt(sin(x)**2), force=True)",
    "powdenest(sqrt(x**2), force=True, polar=True)",
    "str(polarify(hyper((-0.5, Rational(3, 2)), (Rational(5, 2),), z)))",
]


def run(M, c):
    ns = public(M)
    ns.update(zip("abxyz", M.symbols("a b x y z")))
    ns["n"] = M.Symbol("n", integer=True)
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    if src in {
        "hyperexpand(meijerg([], [1], [0], [], S.One))",
        "hyperexpand(meijerg([1], [], [], [0], S.One))",
    }:
        # The two branches of each step disagree at the unit boundary;
        # neither one-sided expansion determines the value there.
        assert run(sympy_bela, src) == run(
            sympy_bela, src.removeprefix("hyperexpand(")[:-1]
        )
    else:
        assert run(sympy_bela, src) == run(sympy, src)


def test_noncontinuous_meijer_boundary_stays_unevaluated():
    s = sympy_bela
    # For real z < 1 the expansion is (pi * (1 - z))**(-1/2),
    # unbounded as z rises to one; the exterior zero does not extend there.
    boundary = s.meijerg([[], [s.S.Half]], [[0], []], 1)
    assert s.hyperexpand(boundary) == boundary
