"""Minimized #26872 positive-handler consequences, not generic normalization."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import pytest
import sympy
import sympy_bela.sympy as s
from support.adoptions.subset_adoptions import POSITIVE_DATA, subset_positive_expected

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import apply, outcome
from just.fuzzing._fuzz_run import _clear

ROWS = POSITIVE_DATA["cases"]


def value(row):
    case = row["case"]
    return apply(case["op"], build(case["desc"], s), case["arg"], s)


@pytest.mark.parametrize("row", ROWS, ids=lambda row: row["id"])
def test_minimized_adopted_subset_outcome(row):
    # Keep every original argument and operation. Neither actual native output
    # nor cached reference values pass through the adoption helper.
    _clear(sympy)
    reference = outcome(row["case"], sympy)
    _clear(s)
    actual = outcome(row["case"], s)
    assert actual == subset_positive_expected(row["case"], reference)
    assert s.Symbol("x").assumptions0 == {"commutative": True}


def test_complement_base_inclusion_exact_membership():
    # ({0,x} symmetric-difference R) \ {x} = R \ {0,x}, even for nonreal x.
    result = value(ROWS[0])
    x = s.Symbol("x")
    points = {
        "-1": s.Integer(-1),
        "0": s.Integer(0),
        "1": s.Integer(1),
        "I": s.I,
    }
    for excluded, replacement in points.items():
        specialized = result.subs(x, replacement)
        for label, point in points.items():
            expected = label not in ("I", "0", excluded)
            assert specialized.contains(point) is s.sympify(expected)


def test_positive_interval_inclusion_preserves_the_original_assumption():
    # p>0 implies [p,2] is contained in [-1,2], including empty p>2 cases.
    p = s.Symbol("p", positive=True)
    assert p.is_positive is True
    assert s.Interval(p, 2).is_subset(s.Interval(-1, 2)) is True
    assert value(ROWS[1]) is s.S.EmptySet
    for endpoint in (s.Rational(1, 2), s.Integer(1), s.Integer(3)):
        assert s.Complement(s.Interval(endpoint, 2), s.Interval(-1, 2)) is s.S.EmptySet


def test_closed_halfopen_difference_exact_membership():
    # p>0: [0,p] symmetric-difference [0,p) = {p}.
    result = value(ROWS[2])
    p, x = s.Symbol("p", positive=True), s.Symbol("x")
    for endpoint in (s.Rational(1, 2), s.Integer(1), s.Integer(2)):
        for replacement in (s.Integer(0), s.Integer(-1), s.I):
            specialized = result.subs(p, endpoint).subs(x, replacement)
            for point in (s.Integer(-1), s.Integer(0), s.Integer(1), s.I, endpoint):
                expected = point == endpoint or point == replacement
                assert specialized.contains(point) is s.sympify(expected)


def test_real_subset_complex_has_empty_boundary():
    # r is real in the original fuzzer input; the symmetric difference is real
    # and hence contained in C. Its difference with C, and boundary, are empty.
    row = ROWS[3]
    assert s.Symbol("r", real=True).is_real is True
    assert build(row["case"]["desc"], s) is s.S.EmptySet
    assert value(row) is s.S.EmptySet


def test_unknown_containment_is_not_replaced_by_a_guess():
    x, y = s.symbols("x y")
    assert s.Interval(0, x).is_subset(s.Interval(0, 1)) is None
    assert s.FiniteSet(x).is_subset(s.FiniteSet(y)) is None
    assert s.Complement(s.FiniteSet(x), s.FiniteSet(y)).is_subset(s.S.EmptySet) is None
