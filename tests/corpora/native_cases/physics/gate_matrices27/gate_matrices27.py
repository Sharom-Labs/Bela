"""Reviewed literal gate-cache adapters over canonical quantum owners."""

from _native_case_types import ST, T

CLASSES = ("IdentityGate", "XGate", "YGate", "ZGate", "PhaseGate", "TGate", "SwapGate")
CASES = []
for cls in CLASSES:
    owner = ST("quantum." + cls, *([0, 1] if cls == "SwapGate" else [0]))
    name = cls + ".get_target_matrix"
    CASES.extend(
        [
            (name, [owner], {}),
            (name, [owner, T("sympy")], {}),
            (name, [owner], {"format": T("unavailable")}),
            (name, [owner, None], {}),
            (name, [owner, []], {}),
        ]
    )
