"""Original symbolic-set cases fixed by upstream 4236dda95d."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import hashlib
import json
from fractions import Fraction

import pytest
import sympy_bela.sympy as s

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_mods_ops import MOD_OPS
from just.fuzzing._fuzz_mods_ops import apply as apply_mod
from just.fuzzing._fuzz_ops import apply

DATA = json.loads(Path(__file__).with_name("symbolic_subset_master.json").read_text())


def scalar(desc, endpoint):
    if desc[0] == "int":
        return desc[1]
    if desc[0] == "rat":
        return Fraction(desc[1], desc[2])
    assert desc == ["sym", "x"]
    return endpoint


def member(desc, point, endpoint):
    """Independent elementary membership, not a second symbolic engine."""
    match desc[0]:
        case "sconst":
            if desc[1] == "Reals":
                return True
            if desc[1] == "Integers":
                return point.denominator == 1
            assert desc[1] == "Naturals"
            return point.denominator == 1 and point > 0
        case "interval":
            left, right = scalar(desc[1], endpoint), scalar(desc[2], endpoint)
            return (point > left if desc[3] else point >= left) and (
                point < right if desc[4] else point <= right
            )
        case "finiteset":
            return any(point == scalar(x, endpoint) for x in desc[1:])
        case "setop":
            left = member(desc[2], point, endpoint)
            right = member(desc[3], point, endpoint)
            return {
                "Union": left or right,
                "Intersection": left and right,
                "Complement": left and not right,
                "SymmetricDifference": left != right,
            }[desc[1]]
        case _:
            raise AssertionError(desc)


@pytest.mark.parametrize("row", DATA["cases"], ids=lambda row: str(row["tsv_line"]))
def test_original_symbolic_set_query(row):
    case = row["case"]
    assert (
        "f" + hashlib.sha256(json.dumps(case, sort_keys=True).encode()).hexdigest()[:16]
        == row["id"]
    )
    expr = build(case["desc"], s)
    actual = (
        apply_mod(case, expr, s)
        if case["op"] in MOD_OPS
        else apply(case["op"], expr, case["arg"], s)
    )
    # Preserve the actual original requested operation, including printers.
    assert str(actual) == row["pin_actual"]["str"]
    assert s.Symbol("x").assumptions0 == {"commutative": True}
    target = actual if case["op"] == "set_complement" else expr
    # Supplemental membership certificates never replace the symbolic query.
    for endpoint in (-2, 0, 1, 3):
        specialized = target.subs(s.Symbol("x"), endpoint)
        for numerator in range(-5, 8):
            point = Fraction(numerator, 2)
            expected = member(case["desc"], point, endpoint)
            if case["op"] == "set_complement":
                expected = expected and not member(case["arg"], point, endpoint)
            assert specialized.contains(
                s.Rational(point.numerator, point.denominator)
            ) == s.sympify(expected)


@pytest.mark.parametrize(
    ("source", "expected"),
    [
        ("Interval(0, 1).is_subset(Interval(-1, 2))", True),
        ("Interval(0, 1).is_subset(Interval.open(-1, 2))", True),
        ("Interval(0, 1).is_subset(Interval.open(0, 2))", False),
        ("Interval(0, Symbol('x')).is_subset(Interval(0, 1))", None),
        ("Interval(0, Symbol('x')).is_subset(S.Reals)", True),
        ("S.Naturals0.is_subset(S.Rationals)", True),
        ("S.Rationals.is_subset(S.Complexes)", True),
        ("S.Reals.is_subset(S.Complexes)", True),
        ("S.Complexes.is_subset(S.Integers)", False),
        (
            "Complement(S.Integers, Interval(0, Symbol('x'))).is_subset(S.Integers)",
            True,
        ),
        (
            (
                "ProductSet(Interval(0, 1), S.Integers).is_subset("
                "ProductSet(Interval(-1, 2), S.Rationals))"
            ),
            True,
        ),
        (
            (
                "ImageSet(Lambda(Symbol('t'), Symbol('t')**3 + Symbol('t')), "
                "S.Reals).is_subset(S.Reals)"
            ),
            True,
        ),
    ],
)
def test_direct_containment_handlers_and_unknown_control(source, expected):
    # #26872's direct rules replace the removed intersection fallback.
    assert eval(source, vars(s)) is expected


@pytest.mark.parametrize("value", [0, 1])
@pytest.mark.parametrize("reverse", [False, True])
def test_mixed_endpoint_singleton_difference_is_empty(value, reverse):
    # The Float inputs here are exactly representable, not approximate bounds.
    assert float(value).as_integer_ratio() == (value, 1)
    left, right = s.Integer(value), s.Float(value)
    if reverse:
        left, right = right, left
    a = s.Interval(left, right)
    b = s.Interval(right, left)
    assert a.contains(value) is s.S.true
    assert b.contains(value) is s.S.true
    assert s.Complement(a, b) is s.S.EmptySet


@pytest.mark.parametrize("replacement", [False, True])
def test_expanded_real_alias_result_has_exact_membership(replacement):
    x = s.Symbol("x")
    base = s.Interval(-s.oo, s.oo) if replacement else s.S.Reals
    value = s.Intersection(
        s.SymmetricDifference(s.FiniteSet(x, x), base), s.Interval(-s.oo, s.oo)
    )
    for excluded in (-1, 0, s.I):
        specialized = value.subs(x, excluded)
        for point in (-1, 0, 1, s.I):
            # Intersecting with Reals removes every non-real point, including
            # an x outside Reals introduced by the symmetric difference.
            expected = point != s.I and point != excluded
            assert specialized.contains(point) == s.sympify(expected)
