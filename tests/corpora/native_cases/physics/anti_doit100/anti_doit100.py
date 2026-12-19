"""Actual quantum anticommutator owners and their operator hook branches."""

from _native_case_types import ST, T

A = ST("quantum.Operator", T("A"))
B = ST("quantum.Operator", T("B"))
SX = ST("quantum.SigmaX", T("q"))
SY = ST("quantum.SigmaY", T("q"))
FA = ST("quantum.FermionOp", T("a"))
FC = ST("quantum.FermionOp", T("a"), 0)
BA = ST("quantum.BosonOp", T("a"))
BC = ST("quantum.BosonOp", T("a"), 0)
GENERIC = ST("quantum.AntiCommutator", A, B)
CASES = [
    ("AntiCommutator.doit", [GENERIC], {}),
    ("AntiCommutator.doit", [GENERIC], {"deep": False, "unused": 7}),
    ("AntiCommutator.doit", [ST("quantum.AntiCommutator", SX, SY)], {}),
    ("AntiCommutator.doit", [ST("quantum.AntiCommutator", FA, FC)], {}),
    ("AntiCommutator.doit", [ST("quantum.AntiCommutator", BA, BC)], {}),
    (
        "AntiCommutator.doit",
        [ST("quantum.AntiCommutator", FA, BA)],
        {"independent": True},
    ),
    ("AntiCommutator.doit", [GENERIC, 1], {}),
    ("AntiCommutator.doit", [], {}),
]
