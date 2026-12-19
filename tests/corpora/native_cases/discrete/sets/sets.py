"""Reviewed shared-API cases: sets."""

from _native_case_types import (
    C,
    E,
    K,
    T,
)

CASES = [
    ("Range.__bool__", [E("Range(0)")], {}),
    ("Range.__bool__", [E("Range(1, 5)")], {}),
    ("Range.__bool__", [E("Range(x, x, 1)")], {}),
    ("Range.__bool__", [E("Range(x, x + 5, 5)")], {}),
    ("Range.__bool__", [E("Range(oo, oo, -1)")], {}),
    # round 11A: Interval's open constructors
    ("Interval.open", [K("Interval"), 0, 1], {}),
    ("Interval.open", [K("Interval"), E("x"), E("y")], {}),
    ("Interval.open", [K("Interval"), 1, 1], {}),
    ("Interval.open", [K("Interval"), 2, 1], {}),
    ("Interval.open", [K("Interval"), E("-oo"), E("oo")], {}),
    ("Interval.open", [K("Interval"), E("1/2"), 3.5], {}),
    ("Interval.Lopen", [K("Interval"), 0, 1], {}),
    ("Interval.Lopen", [K("Interval"), 1, 1], {}),
    ("Interval.Lopen", [K("Interval"), E("-oo"), 5], {}),
    ("Interval.Ropen", [K("Interval"), 0, 1], {}),
    ("Interval.Ropen", [K("Interval"), 3, E("oo")], {}),
    ("Interval.Ropen", [K("Interval"), E("I"), 1], {}),
    ("Interval.Ropen", [K("Interval"), T("a"), 1], {}),
    # round 12B: Set.intersect
    ("Set.intersect", [E("Interval(0, 2)"), E("Interval(1, 3)")], {}),
    ("Set.intersect", [E("Interval(1, 3)"), E("Interval(1, 2)")], {}),
    ("Set.intersect", [E("Interval(0, 2)"), E("Reals")], {}),
    ("Set.intersect", [E("Interval(0, 2)"), E("FiniteSet(x)")], {}),
    ("Set.intersect", [E("FiniteSet(1, 2, x)"), E("Interval(0, 1)")], {}),
    ("Set.intersect", [E("FiniteSet(1, 2, 3)"), E("FiniteSet(2, 3, 4)")], {}),
    ("Set.intersect", [E("Naturals"), E("Interval(-5, 3.5)")], {}),
    (
        "Set.intersect",
        [E("Union(Interval(0, 1), Interval(2, 3))"), E("Interval(0.5, 2.5)")],
        {},
    ),
    ("Set.intersect", [E("Interval(0, 2)"), 1], {}),
    ("Set.intersect", [E("Interval(0, 2)"), E("x")], {}),
    ("Set.intersect", [E("Interval(0, 2)"), T("a")], {}),
    ("Set.intersect", [E("Interval(0, 2)"), None], {}),
    ("Set.intersect", [E("Interval(0, 2)"), [1]], {}),
    ("Set.intersect", [E("EmptySet"), E("Interval(0, 1)")], {}),
    ("Set.intersect", [E("Interval(0, 2)"), E("(1, 2)")], {}),
    # round 12B: imageset
    ("imageset", [E("Lambda(x, x**2)"), E("Interval(-2, 1)")], {}),
    ("imageset", [E("x"), E("2*x"), E("Integers")], {}),
    ("imageset", [(E("x"), E("y")), E("x + y"), E("Integers"), E("Integers")], {}),
    ("imageset", [E("x"), E("x + 1"), E("Interval(0, 1)"), E("Interval(0, 1)")], {}),
    ("imageset", [C("sin"), E("Interval(0, 1)")], {}),
    ("imageset", [C("exp"), E("Interval(0, 1)")], {}),
    ("imageset", [C("atan2"), E("Reals")], {}),
    ("imageset", [C("DiracDelta"), E("Reals")], {}),
    ("imageset", [E("Lambda(x, x)"), E("Interval(0, 1)")], {}),
    ("imageset", [E("Lambda(x, 2*x + 1)"), E("Integers")], {}),
    ("imageset", [E("Lambda(n, n**2)"), E("Range(0, 4)")], {}),
    ("imageset", [1, E("Reals")], {}),
    ("imageset", [E("x")], {}),
    ("imageset", [E("Lambda(x, x)"), 1], {}),
    ("imageset", [E("Lambda(x, x)"), E("Interval(0, 1)"), [1]], {}),
    ("imageset", [E("x"), E("y"), E("FiniteSet(1, 2)")], {}),
    ("imageset", [E("Lambda((x, y), x + y)"), E("FiniteSet(1, 2)")], {}),
]

# to-5000: functional Set policy, including actual C set-expression inputs.
for _method in (
    "union",
    "intersection",
    "complement",
    "symmetric_difference",
    "is_disjoint",
    "isdisjoint",
    "is_subset",
    "issubset",
    "is_proper_subset",
    "is_superset",
    "issuperset",
    "is_proper_superset",
):
    for _left, _right in (
        (E("Interval(0, 2)"), E("Interval(1, 3)")),
        (E("FiniteSet(1, 2)"), E("FiniteSet(1, 2, 3)")),
        (E("EmptySet"), E("FiniteSet(1)")),
        (E("FiniteSet(1)"), E("FiniteSet(1)")),
        (E("Interval(0, 2)"), 1),
        (E("Interval(0, 2)"), T("Interval(1, 3)")),
        (E("Interval(0, 2)"), None),
        (E("Interval(0, 2)"), [1]),
    ):
        CASES.append(("Set." + _method, [_left, _right], {}))
for _element in (0, E("Rational(1,2)"), 3, E("x"), True, T("x")):
    CASES.append(("Set.contains", [E("Interval(0, 2)"), _element], {}))
for _set in (E("FiniteSet(1, 2)"), E("EmptySet"), E("Interval(0, 2)")):
    CASES.append(("Set.powerset", [_set], {}))
for _other in (E("Interval(0, 3)"), E("Interval(0, 1)"), E("FiniteSet(1)")):
    CASES.append(
        ("Union.is_subset", [E("Union(Interval(0, 1), Interval(2, 3))"), _other], {})
    )


# Relational set views: real supported expressions, scalar values, per-owner
# coercion, singleton laziness, variadic shape errors and owned results.
for _owner, _set in (
    ("Interval", E("Interval(0, 2)")),
    ("FiniteSet", E("FiniteSet(1, 2)")),
    ("Union", E("Union(Interval(0, 1), Interval(2, 3))")),
    (
        "Intersection",
        E("Intersection(Interval(0, 2), FiniteSet(1, x), evaluate=False)"),
    ),
    ("Complement", E("Complement(Interval(0, 2), FiniteSet(1), evaluate=False)")),
    (
        "SymmetricDifference",
        E("SymmetricDifference(Interval(0, 2), FiniteSet(1), evaluate=False)"),
    ),
    ("Integers", E("Integers")),
    ("Naturals", E("Naturals")),
    ("Range", E("Range(0, 5, 2)")),
    ("ConditionSet", E("ConditionSet(x, x**2 > 1, Reals)")),
):
    for _symbol in (E("x"), 1):
        CASES.append((_owner + ".as_relational", [_set, _symbol], {}))
for _owner in ("EmptySet", "UniversalSet"):
    for _symbol in (E("x"), 1, None, T("x"), [1]):
        CASES.append((_owner + ".as_relational", [E(_owner), _symbol], {}))
for _symbol in (T("x"), None, True, [1]):
    CASES.append(("FiniteSet.as_relational", [E("FiniteSet(1, 2)"), _symbol], {}))
for _symbol in (T("x"), None, [1]):
    CASES.append(("Interval.as_relational", [E("Interval(0, 2)"), _symbol], {}))
for _symbols in ((E("x"), E("y")), (E("x"),), (1, E("y")), (T("x"), E("y"))):
    CASES.append(
        (
            "ProductSet.as_relational",
            [E("ProductSet(FiniteSet(1, 2), Interval(0, 1))"), *_symbols],
            {},
        )
    )
for _owner, _set in (
    ("Integers", E("Integers")),
    ("Naturals", E("Naturals")),
    ("Range", E("Range(0, 5, 2)")),
):
    for _symbol in (T("x"), None, [1], True):
        CASES.append((_owner + ".as_relational", [_set, _symbol], {}))
for _symbol in (None, T("z"), [1, 2]):
    CASES.append(
        (
            "ConditionSet.as_relational",
            [E("ConditionSet(x, x > 0, Reals)"), _symbol],
            {},
        )
    )
for _symbol in (None, T("z"), 1, (1, 2), [1, 2], (1,), True):
    CASES.append(
        (
            "ConditionSet.as_relational",
            [E("ConditionSet(Tuple(x, y), x < y, ProductSet(Reals, Reals))"), _symbol],
            {},
        )
    )
for _set in ("Interval(0, 2)", "Integers", "FiniteSet(1, 2)"):
    CASES.append(
        ("Contains.as_set", [E("Contains(x, " + _set + ", evaluate=False)")], {})
    )
