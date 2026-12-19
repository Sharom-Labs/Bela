"""The +/-1 heuristic inserts Python literals, not canonical Integer nodes."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from nan_sort_adoptions import LITERAL_EIGEN_VALUES


@pytest.mark.parametrize(
    "matrix_class",
    [
        "Matrix",
        "ImmutableMatrix",
        "SparseMatrix",
        "ImmutableSparseMatrix",
    ],
)
@pytest.mark.parametrize("extra", ["none", "before", "after"])
@pytest.mark.parametrize("multiple", [False, True])
def test_eigen_root_literal_provenance(matrix_class, extra, multiple):
    def run(module):
        x = module.Symbol("x")
        a = getattr(module, matrix_class)(
            [
                [0, 1, 0],
                [0, -1, module.lowergamma(2, x)],
                [-module.oo, -1, 0],
            ]
        )
        if extra == "before":
            a = module.diag(-1, a)
        elif extra == "after":
            a = module.diag(a, -1)
        try:
            result = a.eigenvals(multiple=multiple)
            values = result if multiple else result.keys()
            return (
                "ok",
                [(type(k) is int, module.srepr(k)) for k in values],
                ([] if multiple else list(result.values())),
            )
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = run(sympy)
    if multiple:  # Master #30344: sort NaN, preserving every literal/type flag.
        assert expected == ("err", "TypeError", "Invalid NaN comparison")
        expected = ("ok", LITERAL_EIGEN_VALUES[extra], [])
    assert run(sympy_bela) == expected, (matrix_class, extra, multiple)


@pytest.mark.parametrize("filter_value", [None, "Z", "Q", "R", "I"])
@pytest.mark.parametrize("multiple", [False, True])
def test_roots_literal_filters(filter_value, multiple):
    def run(module):
        x = module.Symbol("x")
        a = module.Matrix(
            [[0, 1, 0], [0, -1, module.lowergamma(2, x)], [-module.oo, -1, 0]]
        )
        try:
            result = module.roots(a.charpoly(), filter=filter_value, multiple=multiple)
            values = result if multiple else result.keys()
            return "ok", [(type(k) is int, module.srepr(k)) for k in values]
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = run(sympy)
    if multiple and filter_value is None:  # Master #30344.
        assert expected == ("err", "TypeError", "Invalid NaN comparison")
        expected = ("ok", LITERAL_EIGEN_VALUES["none"])
    assert run(sympy_bela) == expected, (filter_value, multiple)
