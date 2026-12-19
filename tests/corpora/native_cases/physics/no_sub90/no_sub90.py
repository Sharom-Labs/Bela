"""Actual normal-ordered fermion expressions; C also has a direct owned client."""

from _native_case_types import R

# R evaluates in the selected library's stats namespace; use its root module
# name to import that same library's secondquant constructors, not fixed SymPy.
SQ = "__import__(__name__.split('.')[0]+'.physics.secondquant',fromlist=['NO'])"
NO = R(f"{SQ}.NO({SQ}.Fd(Symbol('a'))*{SQ}.F(Symbol('b')))")
CASES = [("NO.get_subNO", [NO, i], {}) for i in (0, 1, 2, -1, -2, -3, 100, True, 0.5)]
CASES += [
    ("NO.get_subNO", [NO], {}),
    ("NO.get_subNO", [NO, 0], {"extra": True}),
    ("NO.get_subNO", [], {}),
    ("NO.get_subNO", [None, 0], {}),
]
