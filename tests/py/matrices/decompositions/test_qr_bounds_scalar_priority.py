"""QR normalization uses matrix division's reflected-operator priority."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "cls",
    [
        "MutableDenseMatrix",
        "ImmutableDenseMatrix",
        "MutableSparseMatrix",
        "ImmutableSparseMatrix",
    ],
)
@pytest.mark.parametrize(
    "limits", [(-2, -1), (1, 2), (0, 2), ("-oo", "oo"), (0, "oo"), (1, 1)]
)
def test_bounds_normalization(cls, limits):
    def run(M):
        lo, hi = [(-M.oo if v == "-oo" else M.oo if v == "oo" else v) for v in limits]
        m = getattr(M, cls)([[M.AccumBounds(lo, hi)]])
        try:
            q, r = m.QRdecomposition()
            return "ok", M.srepr(q), M.srepr(r)
        except Exception as error:  # noqa: BLE001 - compare container/operator metadata
            return "err", type(error).__name__, str(error), repr(error.args)

    assert run(sympy_bela) == run(sympy)
