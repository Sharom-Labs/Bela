"""Master #30605: do not factor unrelated terms during trig trials."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

# Exact original drift construction, TSV 1872: the huge Float is a finite
# coefficient, not a request to materialize its enormous exact integer ratio.
SOURCE = "Matrix(2,2,[tan(Integer(1)),x,Float('3.14159',5)**Integer(18446744073709551617),Integer(-1)])"


def original(module):
    ns = public(module)
    ns["x"] = module.Symbol("x")
    return eval(SOURCE, ns)


def test_original_matrix_rref(sympy_reference):
    def old_outcome():
        try:
            return "ok", sympy.srepr(original(sympy).rref())
        except Exception as error:  # noqa: BLE001 - retain the real old failure
            return "error", type(error).__name__, str(error)

    old = sympy_reference.expected_value(
        ("targeted_futrig_original_rref", SOURCE), old_outcome
    )
    assert old == ("error", "OverflowError", "too many digits in integer")
    # Literal pinned-master result. The determinant is a nonconstant linear
    # polynomial in x with finite, nonzero coefficient, hence generically
    # invertible. This is not a uniform assertion at singular parameters.
    assert original(sympy_bela).rref() == (sympy_bela.eye(2), (0, 1))


@pytest.mark.parametrize(
    "active,remainder",
    [
        ("sin(x)**2 + cos(x)**2 - 1", "0"),
        ("a*sin(x)**2 + a*cos(x)**2 - a", "0"),
        ("a*sinh(x)**2 - a*cosh(x)**2 + a", "0"),
        (
            "exp(x) - sinh(x) - cosh(x)",
            "exp(x) - sinh(x) - cosh(x)",
        ),
    ],
)
def test_isolated_wide_term_and_active_identities(active, remainder):
    ns = public(sympy_bela)
    ns.update(zip("axz", sympy_bela.symbols("a x z")))
    independent = original(sympy_bela)[1, 0] * ns["z"]
    identity = eval(active, ns)
    expression = independent + identity
    # Matching/Fu leaves the last Euler identity formally unexpanded, as
    # upstream does; this repair does not add a new exp-rewrite algorithm.
    assert identity.rewrite(sympy_bela.exp).expand() == 0
    assert sympy_bela.trigsimp(expression) == independent + eval(remainder, ns)


def test_scalar_pivot_preserves_its_coefficient():
    matrix = original(sympy_bela)
    x = sympy_bela.Symbol("x")
    pivot = -matrix[0, 0] - matrix[1, 0] * matrix[0, 1]
    coefficient = -matrix[1, 0]
    assert coefficient.is_finite is True
    assert coefficient.is_zero is False
    assert pivot.diff(x) == coefficient
    assert sympy_bela.simplify(pivot) == pivot
    assert pivot.equals(0) is False
    assert pivot.is_constant() is False


def test_singular_parameter_is_not_an_unconditional_identity():
    x = sympy_bela.Symbol("x")
    c = sympy_bela.Symbol("c", finite=True, nonzero=True)
    t = sympy_bela.tan(1)
    matrix = sympy_bela.Matrix([[t, x], [c, -1]])
    assert matrix.rref() == (sympy_bela.eye(2), (0, 1))
    singular = matrix.subs(x, -t / c)
    assert singular.det() == 0
    assert singular.rref() == (sympy_bela.Matrix([[1, -1 / c], [0, 0]]), (0,))


@pytest.mark.parametrize(
    "source",
    [
        "z + tan(x)**2",
        "z + sin(x)**2 + cos(x)**2 - 1",
        "z + a*sin(x)**2 + a*cos(x)**2 - a",
        "z + a*sin(x)**2 + a*cos(x)**2 + b",
        "z + sin(x)*cos(y) + sin(y)*cos(x)",
        "z + sinh(x)**2 - cosh(x)**2 + 1",
        "z + a*sinh(x)**2 - a*cosh(x)**2 + a",
        "z + exp(x) - sinh(x) - cosh(x)",
        "z + exp(sympy_I*x) - cos(x) - sympy_I*sin(x)",
        "z + exp(y) + sinh(x)**2 - cosh(x)**2",
        "z + exp(y) + sin(x)**2 + cos(x)**2",
        "z + 2*sin(x)**2 + 2*cos(x)**2 - 2",
    ],
)
def test_numeric_coefficients_and_related_exponentials_stay_active(
    source, sympy_reference
):
    def run(module):
        ns = public(module)
        ns.update(zip("abxyz", module.symbols("a b x y z")))
        ns["sympy_I"] = module.I
        return module.srepr(module.trigsimp(eval(source, ns)))

    expected = sympy_reference.expected_value(
        ("targeted_futrig_preserved_controls", source), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected
