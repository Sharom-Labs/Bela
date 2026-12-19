"""Recursive default evaluation, including shallow identity and live hints."""

from _native_case_types import E

CASES = [
    ("Basic.doit", [E(expr)], kwargs)
    for expr, kwargs in (
        ("2*Integral(x, x)", {}),
        ("2*Integral(x, x)", {"deep": False}),
        ("2*Integral(x, x)", {"deep": True}),
        ("Tuple(Integral(x, x), x)", {}),
        ("Tuple(Integral(x, x), x)", {"deep": False}),
        ("x + y", {"deep": None}),
        ("x + y", {"deep": 0}),
        ("x + y", {"deep": True, "integrals": False}),
        ("sin(Integral(x, x))", {}),
        ("x + Integral(x, x)", {}),
        ("x + Integral(x, x)", {"deep": True}),
        ("x + Integral(x, x)", {"deep": False}),
    )
]
