"""hyper, meijerg and appellf1 against SymPy: construction, properties,
derivatives, expansion, printing and evalf."""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from relational_display import assert_structural_and_relational_display

CASES = [
    "hyper([a, b], [c], z)",
    "hyper([], [], z)",
    "hyper((a, b), (c, d, e), z).diff(z)",
    "hyper((), (), z**2).diff(z)",
    "hyper([0, 1], [0], exp_polar(2*pi*I)).argument",
    "hyper([1, 2], [3], z).ap",
    "hyper([1, 2], [3], z).bq",
    "hyper([1, 2], [3], z).eta",
    "hyper([a, b], [c], z).convergence_statement",
    "hyper([a], [b], z).series(z, 0, 4)",
    "hyper((1, 2), (1, 2, 3), x**2).series(x, 0, 6)",
    "hyperexpand(meijerg([[1, 1], []], [[], []], z))",
    "meijerg([1, 2], [3], [4], [5], z).an",
    "meijerg([1, 2], [3], [4], [5], z).aother",
    "meijerg([1, 2], [3], [4], [5], z).bother",
    "meijerg([1, 2], [3], [4], [5], z).nu",
    "meijerg([1, 2], [3], [4], [5], z).is_number",
    "meijerg([1], [], [], [], z).diff(z)",
    "meijerg([], [1], [2], [], z).diff(z)",
    "meijerg([], [], [], [], z).diff(z)",
    "meijerg([], [], [0, S.Half], [], x).get_period()",
    "meijerg([1], [], [S.Half], [0], x).get_period()",
    "meijerg([1], [1], [0], [0], x)",
    "meijerg([3], [1], [2], [0], x)",
    "appellf1(a, b2, b1, c, x, y)",
    "latex(hyper((1, 2), (3,), z))",
    "latex(meijerg([1, 2], [3], [4], [5], z))",
    "pretty(hyper((1, 2), (3,), z))",
    "pretty(meijerg([1, 2], [3], [4], [5], z))",
    "str(hyper((1, 2), (3,), z))",
    "catalan(n).rewrite(hyper)",
]


def _numeric_cases():
    rng = random.Random(5)

    def rat():
        return f"Rational({rng.randint(-20, 20)}, {rng.choice([1, 2, 3, 4, 7])})"

    out = []
    for _ in range(40):
        p, q = rng.choice([(0, 0), (0, 1), (1, 1), (2, 1), (1, 2), (2, 2), (3, 2)])
        ap = ", ".join(rat() for _ in range(p))
        bq = ", ".join(f"{rng.randint(1, 9)}/{rng.choice([2, 3])}" for _ in range(q))
        z = f"Rational({rng.randint(-9, 9)}, 10)"
        out.append(f"hyper([{ap}], [{bq}], {z}).evalf({rng.choice([15, 30])})")
    for _ in range(10):
        z = f"Rational({rng.randint(1, 9)}, 10)"
        out.append(f"meijerg([S.Half], [], [0], [-S.Half], {z}).evalf()")
    return out


CASES += _numeric_cases()


def run(M, c):
    ns = public(M)
    for v in "abcdesxyz":
        ns[v] = M.Symbol(v)
    ns.update(b1=M.Symbol("b1"), b2=M.Symbol("b2"), n=M.Symbol("n"))
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    if isinstance(v, (bool, type(None), str)):
        return repr(v)
    return M.srepr(v) + " | " + str(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert_structural_and_relational_display(run(sympy_bela, src), run(sympy, src))
