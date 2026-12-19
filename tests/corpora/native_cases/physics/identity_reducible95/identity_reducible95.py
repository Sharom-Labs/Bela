"""Real gate circuits and exact interval semantics."""

from _native_case_types import ST

X = ST("quantum.XGate", 0)
Y = ST("quantum.YGate", 0)
Z = ST("quantum.ZGate", 0)
H = ST("quantum.HadamardGate", 0)
CASES = [
    ("is_reducible", [(X, Y, Z), 1, 0, 3], {}),
    ("is_reducible", [(X, Y, Z), 1, 1, 3], {}),
    ("is_reducible", [(X, Y, Y), 1, 1, 3], {}),
    ("is_reducible", [(H, H), 1, 0, 2], {}),
    ("is_reducible", [(X, X), 1, -1, 2], {}),
    ("is_reducible", [(), None, 0, 0], {}),
    ("is_reducible", [None, None, 2, 1], {}),
    ("is_reducible", [(X,), 1, 0, 2], {}),
    ("is_reducible", [(X,), 1, 0.5, 1], {}),
    ("is_reducible", [], {}),
    ("is_reducible", [(X,), 1, 0, 1], {"bad": True}),
]
