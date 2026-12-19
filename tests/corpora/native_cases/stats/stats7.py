"""RV swapping: differing spaces, repeats, and failed lookup."""

from _native_case_types import ST, T

x = ST("Normal", T("xx"), 0, 1)
y = ST("Normal", T("xx"), 1, 2)
z = ST("Normal", T("zz"), 0, 1)
CASES = [
    ("rs_swap", [[x], [y]], {}),
    ("rs_swap", [[x, z, x], [z, y]], {}),
    ("rs_swap", [[], []], {}),
    ("rs_swap", [[x], [z]], {}),
]
