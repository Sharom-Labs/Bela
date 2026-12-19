"""Engine ownership, Python wrapper identity, and cross-adapter mutation."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "method,args",
    [("row_swap", (0, -1)), ("col_swap", (-1, 0)), ("fill", (sympy_bela.Symbol("x"),))],
)
def test_mutation_is_visible_through_all_aliases(method, args):
    m = sympy_bela.Matrix([[1, 2], [3, 4]])
    expected = sympy.Matrix([[1, 2], [3, 4]])
    expected_args = tuple(sympy.sympify(str(x)) for x in args)
    assert getattr(expected, method)(*expected_args) is None
    assert getattr(m, method)(*args) is None
    assert str(m) == str(expected)


@pytest.mark.parametrize("shape", [(0, 2), (2, 0)])
@pytest.mark.parametrize("method", ["row_swap", "col_swap"])
def test_empty_axis_validation(shape, method):
    def outcome(lib):
        m = lib.zeros(*shape)
        try:
            return getattr(m, method)("bad", "worse")
        except (IndexError, TypeError) as exc:
            return type(exc).__name__, str(exc)

    assert outcome(sympy_bela) == outcome(sympy)
