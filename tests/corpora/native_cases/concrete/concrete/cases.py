"""Reviewed shared-API cases: concrete."""

from _native_case_types import (
    E,
)

CASES = [
    ("Sum", [E("k**2"), E("(k, 1, 10)")], {}),
    ("Sum", [E("k"), E("(k, 0, 2)"), E("(j, 1, 3)")], {}),
    ("Product", [E("k + 1"), E("(k, 1, n)")], {}),
    ("summation", [E("1/2**k"), E("(k, 0, oo)")], {}),
    ("summation", [E("k"), E("(k, 1, n)")], {}),
    ("summation", [E("k**2"), E("(k, 1, 10)")], {}),
    ("summation", [E("x"), E("(x, 1, 2, 3, 4, 5)")], {}),
    ("summation", [E("k")], {}),
    ("product", [E("k"), E("(k, 1, 5)")], {}),
    ("product", [E("k"), E("(k, 1, n)")], {}),
    ("product", [E("2"), E("(k, 1, n)")], {}),
    ("Sum.doit", [E("Sum(k, (k, 1, 10))")], {}),
    ("Sum.doit", [E("Sum(Sum(j, (j, 1, k)), (k, 1, 3))")], {"deep": False}),
    ("Product.doit", [E("Product(k, (k, 1, 4))")], {}),
    ("Sum.is_convergent", [E("Sum(k, (k, 1, 10))")], {}),
    ("Sum.is_absolutely_convergent", [E("Sum(k, (k, 1, 10))")], {}),
    ("Product.is_convergent", [E("Product(k, (k, 1, 4))")], {}),
]
