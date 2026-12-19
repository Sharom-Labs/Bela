"""Real quantum commutators, not the distinct second-quantization class."""

from _native_case_types import ST, T

A = ST("quantum.Operator", T("A"))
B = ST("quantum.Operator", T("B"))
SX = ST("quantum.SigmaX", T("q"))
SY = ST("quantum.SigmaY", T("q"))
FA = ST("quantum.FermionOp", T("a"))
FC = ST("quantum.FermionOp", T("a"), 0)
BA = ST("quantum.BosonOp", T("a"))
BC = ST("quantum.BosonOp", T("a"), 0)
GENERIC = ST("quantum.Commutator", A, B)
CASES = [
    ("quantum.Commutator.doit", [GENERIC], {}),
    ("quantum.Commutator.doit", [GENERIC], {"deep": False, "unused": 7}),
    ("quantum.Commutator.doit", [ST("quantum.Commutator", SX, SY)], {}),
    ("quantum.Commutator.doit", [ST("quantum.Commutator", FC, FA)], {}),
    ("quantum.Commutator.doit", [ST("quantum.Commutator", BC, BA)], {}),
    (
        "quantum.Commutator.doit",
        [ST("quantum.Commutator", BA, FA)],
        {"independent": True},
    ),
    ("quantum.Commutator.doit", [GENERIC, 1], {}),
    ("quantum.Commutator.doit", [], {}),
]
