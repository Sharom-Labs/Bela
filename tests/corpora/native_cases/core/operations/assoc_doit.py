"""Associative evaluation forces canonical reconstruction even when shallow."""

from _native_case_types import E

CASES = [
    ("AssocOp.doit", [E(expr)], hints)
    for expr, hints in (
        ("Mul(x, 1, evaluate=False)", {}),
        ("Mul(x, 1, evaluate=False)", {"deep": False}),
        ("Add(x, 0, evaluate=False)", {"deep": False}),
        ("Add(x, -x, evaluate=False)", {"deep": False}),
        ("Add(x, -x, evaluate=False)", {"deep": True}),
        ("2*Integral(x, x)", {}),
        ("2*Integral(x, x)", {"deep": False}),
        ("2*Integral(x, x)", {"deep": True}),
        ("x + Integral(x, x)", {}),
        ("Mul(x, 1, evaluate=False)", {"deep": None, "evaluate": False}),
    )
]
