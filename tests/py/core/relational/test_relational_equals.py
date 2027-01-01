"""``Relational.equals`` (reversed and different relations, non-relational
others, ``Ne`` and ``And``) and relational simplification with an
irrational common factor, against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "Ne(x, y).equals(Ne(y, x))",
    "(x < y).equals(And(x < y, y < 2))",
    "((sqrt(2)*(-q + r) - sqrt(2)*(q - r)) <= 0).simplify()",
    "((sqrt(2)*q - sqrt(3)*r) <= 0).simplify()",
]


def run(M, src):
    ns = public(M)
    ns.update({str(v): v for v in M.symbols("q r x y")})
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected


def test_reversed_relations_and_nonrelational_other():
    x, y = sympy_bela.symbols("x y")
    assert sympy_bela.Lt(x, y).equals(sympy_bela.Gt(y, x)) is True
    assert sympy_bela.Lt(x, y).equals(sympy_bela.Le(x, y)) is False
    assert sympy_bela.Eq(x, y).equals(x) is None


def test_unequal_sides_do_not_disprove_equivalence_of_relations():
    m = sympy_bela
    x = m.Symbol("x")
    lhs, rhs = m.sqrt(x**2), m.Abs(x)
    assert lhs.equals(rhs) is False
    # Both relations hold only at x = 0, even though their sides differ.
    assert m.Eq(lhs, 0).equals(m.Eq(rhs, 0)) is not False
    # Nor do 2*x and x, which are both 0 at x = 0.
    y = m.Symbol("y")
    assert m.Eq(2 * x, 0).equals(m.Eq(x, 0)) is not False
    assert m.Ne(x + 1, 2).equals(m.Ne(x, 1)) is not False
    assert m.Eq(x, 1).equals(m.Eq(x, 2)) is False
    assert m.Eq(x, y).equals(m.Eq(x, 2 * y)) is False
