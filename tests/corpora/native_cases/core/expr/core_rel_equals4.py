"""Relational equality, including reversal and non-relational inputs."""

from _native_case_types import E

CASES = [
    ("Relational.equals", [E(a), E(b)], kw)
    for a, b, kw in [
        ("Eq(x,y)", "Eq(y,x)", {}),
        ("Eq(x,y)", "Ne(x,y)", {}),
        ("Eq(x,y)", "Eq(x,y+1)", {}),
        ("Eq(x,y)", "Eq(z,t)", {"failing_expression": True}),
        ("Lt(x,y)", "Gt(y,x)", {}),
        ("Lt(x,y)", "Le(x,y)", {}),
        ("Lt(x,y)", "Lt(x,z)", {}),
        ("Le(x+1,y+1)", "Le(x,y)", {}),
        ("Eq(x,y)", "x", {}),
    ]
]
