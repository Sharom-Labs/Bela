"""Reviewed normalized setter and canonical Hadamard matrix fixtures."""

from _native_case_types import ST, T

H = ST("quantum.HadamardGate", 0)
CASES = [
    ("HadamardGate.get_target_matrix", [H], {}),
    ("HadamardGate.get_target_matrix", [H, T("sympy")], {}),
    ("HadamardGate.get_target_matrix", [H, T("unavailable")], {}),
    ("HadamardGate.get_target_matrix", [H, None], {}),
    ("HadamardGate.get_target_matrix", [H, []], {}),
    ("normalized", [False], {}),
    ("normalized", [None], {}),
    ("normalized", [[]], {}),
    ("normalized", [True], {}),
    ("CGate.get_target_matrix", [ST("quantum.CGate", (1,), ST("quantum.Gate", 0))], {}),
    ("CGate.get_target_matrix", [ST("quantum.CGate", (1,), H)], {}),
    (
        "CGate.get_target_matrix",
        [ST("quantum.CGate", (1,), ST("quantum.XGate", 0)), T("sympy")],
        {},
    ),
    ("CGate.get_target_matrix", [ST("quantum.CGate", (1,), H), []], {}),
]

CASES.extend(
    [
        # TODO(new-op): ('CGate.get_target_matrix', [...], {}),
    ]
)

CASES.extend(
    [
        # TODO(new-op): ('Gate.get_target_matrix', [...], {}),
    ]
)
