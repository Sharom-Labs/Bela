"""Measure filters each generated intersection before requesting the next."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("bounds", [(1, 0), (2, -1), (3, 1), (0, -2)])
@pytest.mark.parametrize("point", ["lower", "upper", "separate"])
@pytest.mark.parametrize("real", [False, True])
def test_union_measure_exception_order(bounds, point, real):
    def run(M):
        x = M.Symbol("x", real=True) if real else M.Symbol("x")
        lo, hi = bounds
        p = {"lower": lo, "upper": hi, "separate": hi - 1}[point]
        try:
            u = M.Union(M.Union(M.Interval(lo, x), M.FiniteSet(p)), M.Interval(x, hi))
            return "ok", M.srepr(u.measure)
        except Exception as error:  # noqa: BLE001 - include exact diagnostic order
            return "err", type(error).__name__, str(error), repr(error.args)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "intervals",
    [[(0, 1), (2, 3)], [(0, 2), (1, 3)], [(0, 3), (1, 2)], [(0, 1), (1, 2)]],
)
def test_numeric_measure_control(intervals):
    def run(M):
        return M.srepr(
            M.Union(*(M.Interval(a, b) for a, b in intervals), M.FiniteSet(5)).measure
        )

    assert run(sympy_bela) == run(sympy)
