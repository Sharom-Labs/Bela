"""Two whole calls inheriting the existing zero-free scalar-exp contract."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json
from fractions import Fraction

import pytest
import sympy as S
import sympy_bela.sympy as R
from core_adoption_expectations import adopted_expected
from support.references.nonzero_exp_reference import reference_scalar_exp_guard

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import outcome
from just.fuzzing._fuzz_run import _clear
from just.referee._referee import Value, evaluate, precision

DATA = json.loads((Path(__file__).parent / "data/exp_nonzero_backlog.json").read_text())
CASES = DATA["cases"]


@pytest.mark.parametrize("ident", CASES)
def test_complete_native_outcomes_inherit_only_the_existing_guard(ident):
    row = CASES[ident]
    # Measure Native before any scoped reference modification.
    actual = outcome(row["case"], R)
    _clear(S)
    old = outcome(row["case"], S)
    assert old == row["old"]
    assert actual == adopted_expected(CASES, ident, old) == ["ok", "[]"]
    _clear(S)
    with reference_scalar_exp_guard() as hits:
        reviewed = outcome(row["case"], S)
    assert reviewed == actual and len(hits) == 1


@pytest.mark.parametrize("ident", CASES)
def test_the_held_constructor_is_not_replaced_or_retargeted(ident):
    row = CASES[ident]
    case = dict(row["case"], op="srepr")
    assert outcome(case, R) == outcome(case, S) == row["construction"]


@pytest.mark.parametrize("ident", [k for k in CASES if k.startswith("1794846618:")])
def test_valid_original_polylog_exponents_have_nonzero_384bit_balls(ident):
    expression = build(CASES[ident]["case"]["desc"], S)
    x = S.Symbol("x")
    even = S.Symbol("e", even=True)
    with precision(384):
        for i in range(20):
            # Both signs and both real/complex x; |x|<1 avoids the
            # polylog branch cut, and x!=0 avoids the original pole.
            re = Fraction((-1) ** (i // 2) * (i + 1), 31)
            im = Fraction(0 if i % 2 == 0 else i + 2, 37)
            point = {
                x: Value(re, im, real=not im),
                even: Value(Fraction((-1) ** (i // 3) * (2 + 2 * (i % 3)))),
            }
            argument = evaluate(expression.args[0], point, 384)
            value = argument.exp()
            assert argument.is_finite() and value.is_finite()
            assert not value.contains(0)
            assert (value * (-argument).exp() - 1).contains(0)


def test_nonzero_rule_is_a_field_identity_not_a_hermite_numeric_guess():
    for lib in (S, R):
        z = lib.Symbol("z")
        assert lib.exp(z) * lib.exp(-z) == 1
    # This does NOT claim that the held noninteger Hermite argument is
    # numerically defined everywhere. Wherever it is finite, exp is nonzero;
    # undefined points are not zeros. No Hermite Arb certificate is invented.
