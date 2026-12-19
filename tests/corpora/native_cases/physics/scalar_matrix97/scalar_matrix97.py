"""Real scalar, phase and nonscalar circuit matrices."""

from _native_case_types import ST

X = ST("quantum.XGate", 0)
Y = ST("quantum.YGate", 0)
Z = ST("quantum.ZGate", 0)
H = ST("quantum.HadamardGate", 0)
ZERO = ST("quantum.UGate", (0,), ST("zeros", 2))
CASES = [
    ("is_scalar_nonsparse_matrix", [(X, Y, Z), 1, False], {}),
    ("is_scalar_nonsparse_matrix", [(X, Y, Z), 1, True], {}),
    ("is_scalar_nonsparse_matrix", [(H, H), 1, True], {}),
    ("is_scalar_nonsparse_matrix", [(X,), 1, False], {}),
    ("is_scalar_nonsparse_matrix", [(ZERO,), 1, False], {}),
    ("is_scalar_nonsparse_matrix", [(ZERO,), 1, True], {}),
    ("is_scalar_nonsparse_matrix", [(), 1, False], {}),
    ("is_scalar_nonsparse_matrix", [(0,), 1, False], {}),
    ("is_scalar_nonsparse_matrix", [(0,), 1, True], {}),
    ("is_scalar_nonsparse_matrix", [(2,), 1, True], {}),
    ("is_scalar_nonsparse_matrix", [(X, X), 1, True, 99], {}),
    ("is_scalar_nonsparse_matrix", [None, 1, False], {}),
    ("is_scalar_nonsparse_matrix", [], {}),
]
