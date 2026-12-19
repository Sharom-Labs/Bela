"""Undefined category queries accept arbitrary unobserved operands."""

from _native_case_types import T

CASES = [
    ("Category.hom", [receiver, left, right], {})
    for receiver in [None, 7, T("category")]
    for left, right in [(None, None), (T("A"), T("B")), (1, [])]
]
CASES += [
    ("Category.all_morphisms", [receiver], {})
    for receiver in [None, 7, T("category"), []]
]
CASES += [
    ("Category.hom", [], {"self": None, "A": 1, "B": 2}),
    ("Category.hom", [None], {"B": 2, "A": 1}),
    ("Category.all_morphisms", [], {"self": None}),
    ("Category.hom", [], {}),
    ("Category.hom", [None, 1, 2, 3], {}),
    ("Category.hom", [None, 1, 2], {"A": 3}),
    ("Category.hom", [None, 1, 2], {"wrong": 3}),
    ("Category.all_morphisms", [], {}),
    ("Category.all_morphisms", [None, 1], {}),
    ("Category.all_morphisms", [None], {"self": None}),
    ("Category.all_morphisms", [None], {"wrong": 1}),
]
