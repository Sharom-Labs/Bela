"""Shape boundaries, aliases and mutable input snapshots match SymPy."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_laplace_snapshots_mutable_matrix_parameters(library):
    s = import_compat(library)
    st = importlib.import_module(library + ".stats")
    mu = s.Matrix([0, 0])
    scale = s.eye(2)
    rv = st.Laplace("L", mu, scale)
    assert type(rv.pspace.distribution).__name__ == "MultivariateLaplaceDistribution"
    mu[0] = 99
    scale[0, 0] = 9
    assert rv.pspace.distribution.args == (
        s.ImmutableMatrix([0, 0]),
        s.ImmutableMatrix(s.eye(2)),
    )


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_matrix_pdf_requires_nominal_matrix_not_flag(library):
    s = import_compat(library)
    md = importlib.import_module(library + ".stats.matrix_distributions")

    class Duck:
        is_Matrix = True

        def __str__(self):
            return "duck"

    dist = md.WishartDistribution(3, s.eye(2))
    with pytest.raises(
        ValueError, match="duck should be an isinstance of Matrix or MatrixSymbol"
    ):
        dist.pdf(Duck())
