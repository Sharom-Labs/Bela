"""Actual symbolic-target gates, nested controls, and owned index dictionaries."""

from _native_case_types import ST, E, T

I = E("i")
J = E("j")
X = ST("quantum.XGate", I)
Y = ST("quantum.YGate", J)
H = ST("quantum.HadamardGate", J)
C = ST("quantum.CGate", (I,), ST("quantum.XGate", J))
CASES = [
    ("convert_to_real_indices", [(X, Y, H), {I: 0, J: 1}], {}),
    ("convert_to_real_indices", [(C, X), {I: 1, J: 0}], {}),
    ("convert_to_real_indices", [ST("expr.Mul", X, Y), {I: 1, J: 0}], {}),
    ("convert_to_real_indices", [((I, (J,)),), {I: 3, J: 2}], {}),
    ("convert_to_real_indices", [(E("Tuple(i,j)"),), {I: 2, J: 1}], {}),
    ("convert_to_real_indices", [[I], {I: T("1+1")}], {}),
    ("convert_to_real_indices", [(), {}], {}),
    ("convert_to_real_indices", [(X, Y), {I: 0}], {}),
    ("convert_to_real_indices", [(), []], {}),
    ("convert_to_real_indices", [1, {}], {}),
    ("convert_to_real_indices", [], {}),
    ("convert_to_real_indices", [(), {}], {"bad": True}),
]
