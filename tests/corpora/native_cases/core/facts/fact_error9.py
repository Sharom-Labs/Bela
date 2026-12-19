"""The source exception method accepts an ordinary duck-typed args receiver."""

from _native_case_types import OB, T

KEY = "sympy.core.facts.FactKB"
CASES = [
    ("InconsistentAssumptions.__str__", [OB(KEY, None, args=(1, T("a"), False))], {}),
    (
        "InconsistentAssumptions.__str__",
        [OB(KEY, None, args=(OB(KEY, None), T("b"), True))],
        {},
    ),
    *[
        ("InconsistentAssumptions.__str__", [OB(KEY, None, args=args)], {})
        for args in [(), (1,), (1, 2), (1, 2, 3, 4), None]
    ],
]
