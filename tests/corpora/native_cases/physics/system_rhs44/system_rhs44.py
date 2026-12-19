"""System and SymbolicSystem binding/missing-state cases."""

CASES = [
    (name, args, kw)
    for name, cases in (
        (
            "System.rhs",
            (([], {}), ([None], {}), ([None, 1, 2], {}), ([None], {"bad": 1})),
        ),
        (
            "SymbolicSystem.compute_explicit_form",
            (([], {}), ([None], {}), ([None, 1], {})),
        ),
    )
    for args, kw in cases
]
