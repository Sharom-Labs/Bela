"""Keep factorization stages, literal provenance and coefficient-domain forms."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

from just.fuzzing._fuzz_ops import outcome

CASES = json.loads(
    Path(__file__)
    .parents[1]
    .joinpath("data")
    .joinpath("fuzz_root_forms_20261114.json")
    .read_text()
)


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["index"])
def test_original_spectral_root_forms_match_live_sympy(row):
    reference = outcome(row["case"], sympy)
    actual = outcome(row["case"], sympy_bela)
    if "known_difference" in row:
        # Preserve both original observations: this existing formal-storage
        # policy is not a claim of eigenvalues for an infinite matrix.
        assert reference == row["known_difference"]["sympy"]
        assert actual == row["known_difference"]["sympy_bela"]
    else:
        assert actual == reference


@pytest.mark.parametrize("coefficient", [-2, -1, 0, 1, 2])
def test_cubic_normalization_finite_neighbors(coefficient):
    def run(module):
        y = module.Symbol("y")
        c = module.Symbol("c", complex=True, finite=True)
        matrix = module.Matrix(
            [
                [1, 2, 1 / module.E],
                [3, y, -coefficient * c * y],
                [module.Rational(1, 100), -1, 2],
            ]
        )
        polynomial = matrix.charpoly()
        assert module.simplify(polynomial.all_coeffs()[-1] + matrix.det()) == 0
        return sorted(
            (module.srepr(root), count) for root, count in matrix.eigenvals().items()
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("as_list", [False, True])
def test_public_roots_after_nonfinite_content_cancellation(as_list):
    def run(module):
        t = module.Symbol("t")
        polynomial = module.Poly.from_list([module.nan] * 4, t)
        roots = module.roots(polynomial, multiple=as_list)
        values = roots if as_list else roots.keys()
        return sorted((type(root).__name__, module.srepr(root)) for root in values)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "matrix_class",
    ["Matrix", "ImmutableMatrix", "SparseMatrix", "ImmutableSparseMatrix"],
)
@pytest.mark.parametrize("nonfinite", ["oo", "nan"])
def test_cancelled_nonfinite_content_does_not_manufacture_python_int_roots(
    matrix_class, nonfinite
):
    def run(module):
        atom = getattr(module, nonfinite)
        x = module.Symbol("x")
        matrix = getattr(module, matrix_class)(
            [[0, 1, 2], [-1, 2**x, -1], [x, atom, 0]]
        )
        roots = matrix.eigenvals()
        return sorted(
            (type(root).__name__, module.srepr(root), count)
            for root, count in roots.items()
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("value", [1, 2, 5, 7, 11])
def test_stored_coefficient_sign_relation_has_a_formal_identity(value):
    def run(module):
        t, q = module.symbols("t q")
        # These are the stored coefficients after specializing the matrix's
        # infinity arithmetic, not a finite substitution in the input matrix.
        polynomial = t**3 - 3 * t**2 + (2 - q) * t + q
        assert module.expand(polynomial - (t - 1) * (t**2 - 2 * t - q)) == 0
        finite = polynomial.subs(q, value)
        roots = module.roots(finite, t)
        assert sum(roots.values()) == 3
        for root in roots:
            assert module.simplify(finite.subs(t, root)) == 0
        return sorted((module.srepr(root), count) for root, count in roots.items())

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("coefficient", [-7, -2, 1, 3, 11])
def test_finite_quadratic_neighbors_have_exact_characteristic_residuals(coefficient):
    def run(module):
        y, t = module.symbols("y t")
        matrix = module.Matrix([[y * y, coefficient], [1, -1]])
        roots = matrix.eigenvals()
        polynomial = (t - y * y) * (t + 1) - coefficient
        for root in roots:
            assert module.simplify(polynomial.subs(t, root)) == 0
        return sorted((module.srepr(root), count) for root, count in roots.items())

    assert run(sympy_bela) == run(sympy)
