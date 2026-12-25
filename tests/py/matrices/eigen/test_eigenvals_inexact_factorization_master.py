"""Factor numerical SCC charpolys before roots (master dbb68adac4)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

SOURCE = "Matrix(3,3,[1,0,2,1,0,x,1/Float('1e-20'),0,5])"
PIN = "{Float('-14142135620.730951', precision=53): 1, Float('14142135626.730951', precision=53): 1, Integer(0): 1}"


def original(module):
    ns = public(module)
    ns["x"] = module.Symbol("x")
    return eval(SOURCE, ns)


def test_exact_original_conditioned_scc(sympy_reference):
    def old():
        try:
            return "ok", sympy.srepr(original(sympy).eigenvals())
        except Exception as error:  # noqa: BLE001 - preserve original failure
            return "error", type(error).__name__, str(error)

    expected = sympy_reference.expected_value(
        ("eigenvals_inexact_original_1871", SOURCE), old
    )
    assert expected == (
        "error",
        "NoConvergence",
        "convergence to root failed; try n < 15 or maxsteps > 50",
    )
    matrix = original(sympy_bela)
    values = matrix.eigenvals()
    assert sympy_bela.srepr(values) == PIN
    assert matrix.eigenvals(multiple=True) == list(values)
    # Explicit precision: Float('1e20') alone infers more than 53 bits.
    assert matrix[2, 0] == sympy_bela.Float("1e20", 15)
    # Expanding along the zero column gives lambda *
    # (lambda**2 - 6*lambda + 5 - 2*A), independently of x.
    for value, multiplicity in values.items():
        assert multiplicity == 1
        r = float(value)
        polynomial = r * (r * r - 6 * r + 5 - 2e20)
        scale = max(1.0, abs(r) * (r * r + 6 * abs(r) + 5 + 2e20))
        assert abs(polynomial) / scale < 1e-14


@pytest.mark.parametrize("power", [2, 3])
def test_factor_multiplicity_is_restored(power):
    x = sympy_bela.Symbol("x")
    if power == 2:
        # Similar to a Jordan block: charpoly (lambda-1)**2, but the
        # nonzero off-diagonals keep both coordinates in one SCC.
        block = sympy_bela.Matrix([[sympy_bela.Float(2), 1], [-1, 0]])
        root = sympy_bela.Float(1)
    else:
        # Companion of (lambda-2)**3, another single strongly connected block.
        block = sympy_bela.Matrix([[0, 0, sympy_bela.Float(8)], [1, 0, -12], [0, 1, 6]])
        root = sympy_bela.Float(2)
    matrix = sympy_bela.diag(block, 7)
    matrix[power, 0] = x
    assert matrix.eigenvals() == {root: power, sympy_bela.Integer(7): 1}
    assert matrix.eigenvals(multiple=True) == [root] * power + [sympy_bela.Integer(7)]


@pytest.mark.parametrize("digits,exponent", [(15, 50), (40, 80)])
def test_close_distinct_dyadic_roots_do_not_merge(digits, exponent):
    x = sympy_bela.Symbol("x")
    delta = sympy_bela.Float(2, digits) ** -exponent
    block = sympy_bela.Matrix([[0, -(sympy_bela.Float(1, digits) - delta)], [1, 2]])
    matrix = sympy_bela.diag(block, 7)
    matrix[2, 0] = x
    offset = sympy_bela.Float(2) ** -(exponent // 2)
    assert matrix.eigenvals() == {
        sympy_bela.Float(1) - offset: 1,
        sympy_bela.Float(1) + offset: 1,
        sympy_bela.Integer(7): 1,
    }


@pytest.mark.parametrize(
    "source",
    [
        "Matrix([[1.0,0,0],[x,2,1],[0,0,3]]).eigenvals()",
        "Matrix([[Float(1)*I,1,0],[1,Float(2)*I,0],[x,0,7]]).eigenvals()",
        "Matrix([[1,0,2],[1,0,x],[Float('1e20'),0,5]]).eigenvals(rational=True)",
        "Matrix([[1,x],[0,nan]]).eigenvals()",
        "Matrix([[1,x],[0,oo]]).eigenvals()",
        "Matrix([[Float('3.14159',5)**Integer(18446744073709551617),0],[x,2]]).eigenvals()",
    ],
)
def test_existing_domains_and_linear_blocks_unchanged(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare domain errors
            return "error", type(error).__name__, str(error)

    expected = sympy_reference.expected_value(
        ("eigenvals_factorization_domain_controls", source), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected


def test_a_tiny_eigenvalue_is_not_zero():
    # SymPy gives 0 (docs/known-differences/nroots-returns-zero-for-small-roots.md).
    ns = public(sympy_bela)
    x, tiny = ns["Symbol"]("x"), ns["Float"]("3.14159", 5) ** (-ns["Integer"](2**64 + 1))
    small, large = sorted(ns["Matrix"]([[tiny, 0], [x, 2]]).eigenvals())
    assert abs(small / tiny - 1) < 1e-4 and abs(large - 2) < 1e-12


def test_symbolic_matrix_preserves_nonzero_dyadic_block_determinant():
    # Do not report a rounded-away determinant as a zero eigenvalue.
    x = sympy_bela.Symbol("x")
    a = sympy_bela.Matrix([[sympy_bela.Float(4096, 5), 4095, 0], [4097, 4096, 0], [x, 0, 0]])
    d = sympy_bela.sqrt(4096**2 - 1)
    assert a.eigenvals() == {sympy_bela.S.Zero: 1, 4096 - d: 1, 4096 + d: 1}
    a[1, 0] = 4096
    a[0, 1] = 4096
    assert a.eigenvals()[sympy_bela.S.Zero] == 2
