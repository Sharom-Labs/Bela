"""Remaining matrix operations exposed by the shared Python/C table."""

import importlib

import pytest
import sympy as sp
import sympy_bela.sympy as sr


def capture(f):
    try:
        result = f()
        if isinstance(result, tuple):
            kinds = tuple(type(v).__name__ for v in result)
        else:
            kinds = type(result).__name__
        return "ok", str(result), kinds
    except Exception as exc:  # noqa: BLE001 - oracle comparison
        return type(exc).__name__, str(exc)


@pytest.mark.parametrize("name", ["lll", "lll_transform"])
@pytest.mark.parametrize("kind", ["Matrix", "ImmutableMatrix", "SparseMatrix"])
@pytest.mark.parametrize(
    "data",
    [
        [[1, 2, 3], [3, 4, 5]],
        [[1, 2], [2, 4]],
        [[1, 2], [3, 4], [5, 6]],
        [[1.5, 2], [3, 4]],
        [],
    ],
)
@pytest.mark.parametrize("delta", [None, 0.8, 0.25, "0.75"])
def test_lll(name, kind, data, delta):
    def run(lib):
        m = getattr(lib, kind)(data)
        return capture(
            lambda: getattr(m, name)(**({} if delta is None else {"delta": delta}))
        )

    assert run(sr) == run(sp)


@pytest.mark.parametrize("method", ["LDL", "LU", "GE", "CH", "bad"])
@pytest.mark.parametrize("name", ["solve", "solve_least_squares"])
@pytest.mark.parametrize(
    "data", [[[3, 1], [1, 2]], [[1, 2], [2, 4]], [[1, 2, 3]], [[1], [2]]]
)
@pytest.mark.parametrize("kind", ["SparseMatrix", "ImmutableSparseMatrix"])
def test_sparse_solve(method, name, data, kind):
    def run(lib):
        m = getattr(lib, kind)(data)
        rhs = lib.Matrix([1] * m.rows)
        return capture(lambda: getattr(m, name)(rhs, method=method))

    assert run(sr) == run(sp)


@pytest.mark.parametrize("name", ["row_list", "col_list"])
@pytest.mark.parametrize("kind", ["SparseMatrix", "ImmutableSparseMatrix"])
def test_entries(name, kind):
    def run(lib):
        x = lib.Symbol("x")
        m = getattr(lib, kind)([[0, x, 2], [3, 0, 4]])
        return capture(lambda: getattr(m, name)())

    assert run(sr) == run(sp)


@pytest.mark.parametrize("name", ["add", "scalar_multiply"])
@pytest.mark.parametrize("kind", ["SparseMatrix", "ImmutableSparseMatrix"])
def test_arithmetic(name, kind):
    def run(lib):
        m = getattr(lib, kind)([[1, 2], [3, 4]])
        b = lib.Matrix([[2, 3], [4, 5]]) if name == "add" else lib.Symbol("x")
        return capture(lambda: getattr(m, name)(b))

    assert run(sr) == run(sp)


@pytest.mark.parametrize(
    "expr", ["x", "(x+y)*(x-y)", "x*(x+y) - x*y", "sin(x)**2+cos(x)**2", "0"]
)
@pytest.mark.parametrize("withsimp", [False, True])
def test_dotprodsimp(expr, withsimp):
    def run(lib):
        f = importlib.import_module(f"{lib.__name__}.simplify.simplify").dotprodsimp
        return capture(lambda: f(lib.sympify(expr), withsimp=withsimp))

    assert run(sr) == run(sp)


def test_immutable_sparse_reflected_scalar_operator():
    for lib in (sr, sp):
        matrix = lib.ImmutableSparseMatrix([[1, 2], [0, 3]])
        result = lib.Symbol("x") * matrix
        assert type(result) is type(matrix)


@pytest.mark.parametrize("withsimp", [False, True])
def test_dotprodsimp_non_basic_passthrough(withsimp):
    function = importlib.import_module("sympy_bela.sympy.simplify.simplify").dotprodsimp
    for value in (None, True, 1, 0.5, "x+x", [], {}, object(), sr.Matrix.eye(2)):
        result = function(value, withsimp=withsimp)
        if withsimp:
            assert result[0] is value
            assert result[1] is False
        else:
            assert result is value
