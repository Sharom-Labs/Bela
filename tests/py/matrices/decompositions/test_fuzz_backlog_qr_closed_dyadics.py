"""Closed-root/dyadic full-span QR keeps complete factors, not a third column."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from qr_closed_dyadic_reference import certify_prefix, reference_qr_closed_dyadic
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import outcome, text

DATA = json.loads(
    (Path(__file__).parents[1] / "data/qr_closed_dyadics.json").read_text()
)
CASES = {row["id"]: row for row in DATA["cases"]}


@pytest.mark.parametrize("ident", CASES)
def test_complete_original_and_actual_shrinker_factors_match_certified_source(ident):
    row = CASES[ident]
    source = build(row["case"]["desc"], S)
    native = build(row["case"]["desc"], R)
    assert S.srepr(source) == R.srepr(native)
    certify_prefix(source)
    S.core.cache.clear_cache()
    assert outcome(row["case"], S) == row["sympy"]
    assert [m.shape for m in S.sympify(row["sympy"][1])] == [(2, 3), (3, 3)]
    S.core.cache.clear_cache()
    with reference_qr_closed_dyadic(source) as hits:
        expected = outcome(row["case"], S)
    assert hits == [S.srepr(source)]
    assert expected == row["reviewed"]
    q, r = native.QRdecomposition()
    assert (q.shape, r.shape) == ((2, 2), (2, 3))
    assert tuple(expected) == corrected(
        ("qr.full-span", "closed-dyadic-" + ident), tuple(row["sympy"])
    )
    if ident == "original":
        # The archived correction still expands the Float offset; the
        # live implementation now retains the exact stored dyadic.
        exact = native.copy()
        z = next(iter(native.free_symbols))
        exact[0, 1] = z - R.Rational(5, 2)
        assert (q, r) == exact.QRdecomposition()
    else:
        assert ("ok", text((q, r), R)) == tuple(expected)
    S.core.cache.clear_cache()
    assert outcome(row["case"], S) == row["sympy"]


def test_closed_dyadic_qr_reconstructs_near_a_nonzero_pivot():
    flint = pytest.importorskip("flint")
    from just.referee._referee import Evaluator, precision

    z = R.Symbol("z")
    matrix = R.Matrix(
        [[R.sqrt(3) / 2, z - R.Float("2.5"), R.exp(R.S.Half)], [-1, 5, 1]]
    )
    q, r = matrix.QRdecomposition()
    a, q, r = [S.sympify(R.srepr(item)) for item in (matrix, q, r)]
    from just.fuzzing._fuzz_adversarial_oracle import closed_dyadic_qr_reconstruction

    assert (
        closed_dyadic_qr_reconstruction(S, a, q, r)["scope"] == "generic-nonzero-pivot"
    )
    assert (
        closed_dyadic_qr_reconstruction(S, a, S.eye(2), S.zeros(2, 3))["kind"]
        == "refuted"
    )
    with precision(192):
        acb = flint.acb
        for perturbation in (acb(10) ** -6, acb(0, 1) * acb(10) ** -6):
            ev = Evaluator(
                {S.Symbol("z"): (5 - 5 * acb(3).sqrt()) / 2 + perturbation},
                analytic=False,
            )
            for i in range(2):
                for j in range(3):
                    residual = sum(ev(q[i, k]) * ev(r[k, j]) for k in range(2)) - ev(
                        a[i, j]
                    )
                    assert abs(residual) < acb(10).real ** -30
                for j in range(2):
                    residual = sum(
                        ev(q[k, i]).conjugate() * ev(q[k, j]) for k in range(2)
                    ) - int(i == j)
                    assert abs(residual) < acb(10).real ** -30
