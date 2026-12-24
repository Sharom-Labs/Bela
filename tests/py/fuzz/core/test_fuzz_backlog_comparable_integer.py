"""Legacy assumption queries inherit the existing #28231 integer guard."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
import sympy as S
import sympy_bela.sympy as R
from core_adoption_expectations import adopted_expected, load_adoptions
from support.references.integer_comparable_reference import reference_integer_comparable

from just.fuzzing._fuzz_ops import outcome

DATA = load_adoptions("data/comparable_integer_backlog.json")
CASES = DATA["cases"]


# A remainder of a number that isn't real: SymPy takes it for real, though
# Mod(I, 100**2) = I - 100**2*floor(I/100**2) = I, and gives it a sign. (In the
# first case it is the argument of csch.) What is left are is_commutative,
# is_number, and is_polynomial.
NOT_REAL = ["1794704572:69", "1794704572:69-minimum", "1794876323:213-minimum"]
NO_SIGN = ["ok", str([None] * 21 + [True, True, True, None, None])]


@pytest.mark.parametrize("ident", CASES)
def test_originals_and_actual_minima_retain_full_property_vectors(ident):
    row = CASES[ident]
    old = outcome(row["case"], S)
    assert old == row["old"] == ["err", "TypeError"]
    adopted = adopted_expected(CASES, ident, old)
    assert outcome(row["case"], R) == (NO_SIGN if ident in NOT_REAL else adopted)
    assert row["master"] == row["expected"]


def test_a_remainder_of_a_number_that_is_not_real():
    remainder = R.Mod(R.I, 10000)
    value = R.I - 10000 * R.floor(R.I / 10000)
    assert value == R.I and value.is_real is False
    assert remainder.is_real is not True
    assert remainder.is_nonnegative is not True


@pytest.mark.parametrize("ident", CASES)
def test_failure_is_in_construction_not_an_assumption_handler(ident):
    case = dict(CASES[ident]["case"], op="srepr")
    assert outcome(case, S) == ["err", "TypeError"]
    with reference_integer_comparable():
        assert outcome(case, S) == outcome(case, R)


@pytest.mark.parametrize("imaginary", ["1", "pi"])
@pytest.mark.parametrize("denominator", [10000, 100000000])
def test_nonreal_mod_arguments_are_exactly_preserved(imaginary, denominator):
    def args(lib):
        real = lib.Integer(1) if imaginary == "1" else lib.pi
        return lib.I * real, lib.Integer(denominator)

    numerator, divisor = args(S)
    quotient = numerator / divisor
    # These facts follow from independent scalar constructors, not from
    # SymPy's Mod evaluator or a numerical guess about complex remainders.
    assert quotient.is_real is False
    assert quotient.is_comparable is False
    assert S.im(quotient).is_positive is True
    assert int(quotient) == 0  # The exact 1.14 coarse-rounding defect.
    with reference_integer_comparable():
        with pytest.raises(TypeError, match="non-comparable"):
            int(quotient)
        held = S.Mod(numerator, divisor)
        assert held.func is S.Mod
        assert held.args == (numerator, divisor)
    numerator, divisor = args(R)
    held = R.Mod(numerator, divisor)
    assert held.func is R.Mod
    assert held.args == (numerator, divisor)
    with pytest.raises(TypeError, match="non-comparable"):
        int(numerator / divisor)


@pytest.mark.parametrize("value", ["7/3", "-7/3", "pi", "-pi", "0", "12"])
def test_comparable_integer_controls_keep_their_original_result(value):
    old = int(S.sympify(value))
    with reference_integer_comparable():
        assert int(S.sympify(value)) == old
    assert int(R.sympify(value)) == old
