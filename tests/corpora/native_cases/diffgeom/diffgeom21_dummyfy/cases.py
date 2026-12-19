"""Real symbols, assumptions, repeated symbols, Basic operands and errors."""

from _native_case_types import E, T

CASES = [
    ("dummyfy", [[], []], {}),
    ("dummyfy", [[E("x")], [E("x**2+1")]], {}),
    ("dummyfy", [[E("x"), E("y")], [E("x+y"), E("x*y")]], {}),
    ("dummyfy", [[E("x"), E("x")], [E("x+1")]], {}),
    ("dummyfy", [[E("1")], [E("x+1")]], {}),
    ("dummyfy", [[1], [E("x")]], {}),
    # Keep parsed-expression and literal-string inputs distinct in both
    # adapters: source _sympify rejects a literal string rather than parsing.
    ("dummyfy", [[E("x")], [E("x")]], {}),
    ("dummyfy", [[E("x")], [T("x")]], {}),
    ("dummyfy", [[E("x")], []], {}),
    ("dummyfy", [[], [E("x+1")]], {}),
]
