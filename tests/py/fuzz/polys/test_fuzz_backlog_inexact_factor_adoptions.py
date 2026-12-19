"""Whole apart calls inheriting the existing finite inexact-domain repair."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from core_adoption_expectations import adopted_expected
from support.references.inexact_factor_reference import reference_inexact_factor_domain

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import outcome

DATA = json.loads(
    (Path(__file__).resolve().parent / "data/inexact_factor_backlog.json").read_text()
)
CASES = DATA["cases"]


@pytest.mark.parametrize("ident", CASES)
def test_original_and_actual_minimum_keep_complete_literal_outcomes(ident):
    row = CASES[ident]
    old = outcome(row["case"], S)
    assert old == row["old"] == ["err", "TypeError"]
    assert outcome(row["case"], R) == adopted_expected(CASES, ident, old)


@pytest.mark.parametrize("ident", CASES)
def test_constructors_are_not_retargeted(ident):
    case = dict(CASES[ident]["case"], op="srepr")
    old = outcome(case, S)
    assert old[0] == "ok"
    assert outcome(case, R) == old


@pytest.mark.parametrize("bits", [20, 53, 103])
def test_public_native_factor_list_preserves_precision_and_exact_dyadic_identity(bits):
    def run(lib):
        x, p = lib.symbols("x p")
        domain = lib.RealField(bits).poly_ring(p)
        poly = lib.Poly(lib.Float("0.5", 20) * p * (x + 1) ** 2, x, domain=domain)
        coefficient, factors = poly.factor_list()
        assert coefficient == lib.Float("0.5", precision=bits) * p
        assert len(factors) == 1 and factors[0][1] == 2
        factor = factors[0][0]
        assert factor.domain == domain
        assert factor.as_expr() == lib.Float("1", precision=bits) * (x + 1)
        return lib.srepr((coefficient, factors))

    with reference_inexact_factor_domain():
        expected = run(S)
    assert run(R) == expected


@pytest.mark.parametrize("lib", [S, R])
def test_complex_composite_factorization_remains_unsupported(lib):
    x, p = lib.symbols("x p")
    poly = lib.Poly(lib.Float("0.5") * p * (x + 1) ** 2, x, domain=lib.CC.poly_ring(p))
    with (
        reference_inexact_factor_domain(),
        pytest.raises(TypeError, match="PolyElement"),
    ):
        poly.factor_list()


@pytest.mark.parametrize("ident", DATA["uncredited"])
def test_other_three_whole_reference_outcomes_are_unchanged_and_not_waived(ident):
    row = DATA["uncredited"][ident]
    assert outcome(row["case"], S) == row["old"]
    with reference_inexact_factor_domain():
        assert outcome(row["case"], S) == row["old"]
    if ident == "1794843287:57":
        # docs/known-differences/apart-distribution-loses-signed-infinity.md:
        # require the complete corrected output, not the wrong expansion.
        original = build(row["case"]["desc"], S)
        assert outcome(row["case"], R) == ["ok", S.srepr(original)]

        def specialize(result, lib):
            values = {"p": 2, "k": -2, "x": 1, "y": lib.pi / 2}
            return result.subs(
                {symbol: values[symbol.name] for symbol in result.free_symbols},
                simultaneous=True,
            )

        assert specialize(original, S) == S.oo
        assert specialize(S.apart(original, S.Symbol("x")), S) is S.nan
        native = build(row["case"]["desc"], R)
        assert specialize(R.apart(native, R.Symbol("x")), R) == R.oo
    else:
        assert outcome(row["case"], R) == row["native"]
    assert ident not in CASES
