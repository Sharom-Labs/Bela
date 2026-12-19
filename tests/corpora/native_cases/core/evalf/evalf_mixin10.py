"""The existing EvalfMixin numerical protocol, including no-answer identity."""

from _native_case_types import E

CASES = [
    ("EvalfMixin._evalf", [E("sqrt(2)"), 53], {}),
    ("EvalfMixin._evalf", [E("x"), 53], {}),
    ("EvalfMixin._evalf", [E("1"), 53], {}),
    ("EvalfMixin._evalf", [E("pi"), 80], {}),
    ("EvalfMixin._evalf", [E("I"), 53], {}),
    ("EvalfMixin._evalf", [E("1 + sqrt(2)"), 53], {}),
    ("EvalfMixin._evalf", [E("x"), 53.0], {}),
]
