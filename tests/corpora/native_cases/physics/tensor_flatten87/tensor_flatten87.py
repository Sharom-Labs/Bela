"""Canonical expression factors and actual class receiver (unused by Source)."""

from _native_case_types import C, E

CASES = [
    ("TensorProduct.flatten", [C("TensorProduct"), items], {})
    for items in (
        [],
        [E("x")],
        [E("2*x"), E("3*y")],
        [E("-2*x"), E("x+y")],
        (E("x**2"), E("sin(x)")),
        [E("2*Symbol('A',commutative=False)*Symbol('B',commutative=False)")],
        [3],
        [None],
        None,
    )
]
CASES += [
    ("TensorProduct.flatten", [C("TensorProduct")], {}),
    ("TensorProduct.flatten", [C("TensorProduct"), []], {"extra": True}),
]
