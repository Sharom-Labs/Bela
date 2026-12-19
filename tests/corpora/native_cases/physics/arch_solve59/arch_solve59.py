"""Arch.solve binding errors; independent clients exercise loaded structural solves."""

CASES = [
    ("Arch.solve", args, kw)
    for args, kw in (([], {}), ([None, None], {}), ([None], {"unknown": True}))
]
