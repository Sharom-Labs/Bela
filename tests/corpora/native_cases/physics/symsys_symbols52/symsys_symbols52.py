"""Symbol-query binding and missing protocol state (real math has dedicated tests)."""

CASES = [
    (name, args, kwargs)
    for name in (
        "SymbolicSystem.constant_symbols",
        "SymbolicSystem.dynamic_symbols",
        "find_dynamicsymbols",
    )
    for args, kwargs in (
        ([], {}),
        ([None], {}),
        ([None, None, None, None], {}),
        ([None], {"unknown": True}),
    )
]
