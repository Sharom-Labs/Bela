"""Real gate lists with deterministic outcomes, including singleton draws."""

from _native_case_types import ST

X = ST("quantum.XGate", 0)
Y = ST("quantum.YGate", 0)
Z = ST("quantum.ZGate", 0)
H = ST("quantum.HadamardGate", 0)
S = ST("quantum.PhaseGate", 0)
CASES = [
    ("random_identity_search", [(X,), 2, 1], {}),
    ("random_identity_search", [(H,), 2, 1], {}),
    ("random_identity_search", [(S,), 4, 1], {}),
    ("random_identity_search", [(X,), 1, 1], {}),
    ("random_identity_search", [(X, Y, Z), 1, 1], {}),
    ("random_identity_search", [(X,), 0, 1], {}),
    ("random_identity_search", [(X,), -1, 1], {}),
    ("random_identity_search", [(), 0, 1], {}),
    ("random_identity_search", [(), 1, 1], {}),
    ("random_identity_search", [(X,), 0.5, 1], {}),
    ("random_identity_search", [], {}),
    ("random_identity_search", [(X,), 2, 1], {"bad": True}),
]
