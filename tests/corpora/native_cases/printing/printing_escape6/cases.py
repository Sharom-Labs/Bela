"""Plaintext LaTeX escaping and error parity."""

from _native_case_types import T

CASES = [
    ("latex_escape", [T(s)], {}) for s in ["", "x_1^2 & y", "\\{}%$#~", "α_β\\gamma"]
] + [("latex_escape", [s], {}) for s in [3, None]]
