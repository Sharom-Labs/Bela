"""Accuracy-tracking raw binary sums, not ordinary mpf addition."""

from _native_case_types import E

ONE = (0, 1, 0, 1)
NEG = (1, 1, 0, 1)
INF = (0, 0, -456, -2)
NINF = (1, 0, -789, -3)
NAN = (0, 0, -123, -1)

CASES = [
    ("add_terms", [terms, 20, 15], {})
    for terms in (
        [],
        [(None, None)],
        [((0, 0, 0, 0), None)],
        [(ONE, 20)],
        [[ONE, 20]],
        [(None, None), (ONE, 20)],
        [(ONE, 20), (ONE, 20)],
        [(ONE, 20), (NEG, 10)],
        [(NEG, 5), (NEG, 20)],
        [(ONE, 20), (INF, 20)],
        [(INF, 20), (NINF, 20)],
        [(ONE, 20), (NAN, 20)],
        [(NINF, 20), (NINF, 20)],
        [(ONE, 20), (([0], 1, 0, 1), -1)],
        [(ONE, E("Integer(20)")), (ONE, E("Integer(15)"))],
        [(ONE, 10.5), (ONE, 20)],
        [(ONE, 10), ((0, 1, 10**25, 1), 20)],
        [((0, 1, 10**25, 1), 20), (ONE, 10)],
        [((0, 1, 1000, 1), 20), ((1, 1, 1000, 1), 10), (ONE, 20)],
    )
]
CASES += [
    (
        "add_terms",
        [
            [
                ((i % 2, 2 * i + 1, (i % 7) - 3, (2 * i + 1).bit_length()), 20 - i)
                for i in range(1, count)
            ],
            prec,
            target,
        ],
        {},
    )
    for count in (3, 7, 15)
    for prec in (5, 20)
    for target in (3, 10, 30)
]
CASES += [
    ("add_terms", [[(ONE, 20), (NEG, 20)], None, None], {}),
    ("add_terms", [[(ONE, 20)], None, None], {}),
    ("add_terms", [[], None, None], {}),
    ("add_terms", [[(ONE, 20), (ONE, 20)], 20, 10**30], {}),
]
CASES += [
    ("add_terms", [[(ONE, 20), (ONE, 20)], prec, target], {})
    for prec, target in (
        (20.5, 15),
        (float("inf"), 15),
        (float("-inf"), 15),
        (float("nan"), 15),
        (20, 15.0),
        (20, 1.5),
        (20, float("nan")),
    )
]
CASES += [
    ("add_terms", [[(ONE, accuracy), (NEG, accuracy)], 20, 15], {})
    for accuracy in (10.5, E("Integer(20)"))
]
