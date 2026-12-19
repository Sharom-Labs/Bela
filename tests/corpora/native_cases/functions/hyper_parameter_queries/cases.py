"""Public hyperexpand helper queries, with portable named parameter records."""

from _native_case_types import RO, E


def hf(ap=(), bq=()):
    return RO("sympy.simplify.hyperexpand.Hyper_Function", ap=list(ap), bq=list(bq))


def gf(an=(), ap=(), bm=(), bq=()):
    return RO(
        "sympy.simplify.hyperexpand.G_Function",
        an=list(an),
        ap=list(ap),
        bm=list(bm),
        bq=list(bq),
    )


CASES = (
    [
        ("Hyper_Function.build_invariants", [hf(ap, bq)], {})
        for ap, bq in [
            ([], []),
            ([1], []),
            ([-2, -1, 1, 2], [1, 3]),
            (
                [E("Rational(1, 2)"), E("Rational(1, 3)"), E("Rational(-1, 2)"), -2],
                [1, 2],
            ),
            ([E("a"), E("a+1"), E("b")], [E("b+2")]),
            ([E("sqrt(2)"), E("sqrt(2)+1")], []),
        ]
    ]
    + [
        ("Hyper_Function.difficulty", [hf(ap, bq), hf(tp, tq)], {})
        for ap, bq, tp, tq in [
            ([], [], [], []),
            ([1], [], [1], []),
            ([1], [], [3], []),
            ([1, 2], [3], [2, 4], [1]),
            ([-1], [], [1], []),
            ([E("Rational(1, 2)")], [], [1], []),
            ([1], [], [], []),
            ([], [1], [], [2]),
            ([E("a")], [E("b")], [E("a+2")], [E("b-1")]),
        ]
    ]
    + [
        ("G_Function.compute_buckets", [gf(an, ap, bm, bq)], {})
        for an, ap, bm, bq in [
            ([], [], [], []),
            ([1, 2, 3], [3, 2, 1], [3, 1, 2], [1, 3, 2]),
            (
                [E("Rational(1, 2)"), E("Rational(3, 2)"), E("Rational(1, 3)")],
                [],
                [],
                [],
            ),
            ([E("a")], [E("b")], [E("a+1")], [E("b-2")]),
            ([1, 1], [2, 2], [3, 3], [4, 4]),
        ]
    ]
)
