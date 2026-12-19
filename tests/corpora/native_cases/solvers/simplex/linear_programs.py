"""Symbolic LP endpoints and their exact named exceptions."""

from _native_case_types import E

CASES = [
    ("lpmin", [E("x"), [E("x>=0")]], {}),
    ("lpmin", [E("x+y"), [E("x>=0"), E("y>=0"), E("x+y>=2")]], {}),
    ("lpmin", [E("x"), [E("x<=0")]], {}),
    ("lpmin", [E("x"), [E("x>=1"), E("x<=0")]], {}),
    ("lpmin", [E("x"), [E("x>0")]], {}),
    ("lpmax", [E("x"), [E("x<=1")]], {}),
    ("lpmax", [E("x+2*y"), [E("x>=0"), E("y>=0"), E("x<=3"), E("y<=2")]], {}),
    ("lpmax", [E("x"), [E("x>=0")]], {}),
    ("lpmax", [E("x"), [E("x>=1"), E("x<=0")]], {}),
    ("lpmax", [E("x"), [E("x>0")]], {}),
]
