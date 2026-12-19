"""Physical vector query binding (real vectors/protocols have focused clients)."""

CASES = [
    (name, args, kw)
    for name in ("Vector.free_symbols", "Vector.free_dynamicsymbols")
    for args, kw in (
        ([], {}),
        ([None], {}),
        ([None, None], {}),
        ([None, None, None], {}),
        ([None, None], {"unknown": True}),
    )
]
