"""Intrinsic abstract bodies: their only exact result is a bare exception."""

CASES = [
    ("Module.identity_hom", [None], {}),
    ("Module.is_zero", [None], {}),
    ("Module.is_submodule", [None, None], {}),
    ("Module.multiply_ideal", [None, None], {}),
    ("Module.quotient_module", [None, None], {}),
    ("Module.submodule", [None], {}),
    ("Module.submodule", [None, None, 3, [1, 2]], {}),
]
