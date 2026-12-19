"""Actual NO expressions with concrete and ambiguous Fermi indices."""

from _native_case_types import R

SQ = "__import__(__name__.split('.')[0]+'.physics.secondquant',fromlist=['NO'])"
CONCRETE = R(
    f"{SQ}.NO({SQ}.Fd(Symbol('a',above_fermi=True))*{SQ}.F(Symbol('b',above_fermi=True)))"
)
AMBIGUOUS = R(f"{SQ}.NO({SQ}.Fd(Symbol('p'))*{SQ}.F(Symbol('q')))")
CASES = [
    ("NO.doit", [CONCRETE], hints)
    for hints in (
        {},
        {"remove_brackets": False},
        {"remove_brackets": False, "deep": False},
        {"unused": True},
    )
]
CASES += [
    ("NO.doit", [R(f"{SQ}.NO({SQ}.Fd(Dummy('p'))*{SQ}.F(Dummy('q')))")], {}),
    ("NO.doit", [AMBIGUOUS], {}),
    ("NO.doit", [AMBIGUOUS], {"remove_brackets": False}),
    ("NO.doit", [], {}),
    ("NO.doit", [None], {}),
    ("NO.doit", [None], {"remove_brackets": False}),
    ("NO.doit", [CONCRETE, 1], {}),
]
