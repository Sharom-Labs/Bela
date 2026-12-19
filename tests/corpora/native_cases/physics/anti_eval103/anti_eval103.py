"""Canonical bracket evaluation on real operators and symbolic factors."""

from _native_case_types import ST, C, E, T

CLS = C("physics.quantum.anticommutator.AntiCommutator")
A = ST("quantum.Operator", T("A"))
B = ST("quantum.Operator", T("B"))
CASES = [
    ("AntiCommutator.eval", [CLS, E("0"), A], {}),
    ("AntiCommutator.eval", [CLS, A, E("0")], {}),
    ("AntiCommutator.eval", [CLS, A, A], {}),
    ("AntiCommutator.eval", [CLS, E("x"), A], {}),
    ("AntiCommutator.eval", [CLS, E("2"), E("3")], {}),
    ("AntiCommutator.eval", [CLS, A, B], {}),
    ("AntiCommutator.eval", [CLS, B, A], {}),
    ("AntiCommutator.eval", [CLS, ST("expr.Mul", E("2"), A), B], {}),
    (
        "AntiCommutator.eval",
        [CLS, ST("expr.Mul", E("-2"), A), ST("expr.Mul", E("3"), B)],
        {},
    ),
    ("AntiCommutator.eval", [CLS, None, A], {}),
    ("AntiCommutator.eval", [CLS, True, True], {}),
    ("AntiCommutator.eval", [CLS, 1.2, 1.2], {}),
    ("AntiCommutator.eval", [CLS, T("same"), T("same")], {}),
    ("AntiCommutator.eval", [CLS, E("1"), E("2")], {"bad": True}),
    ("AntiCommutator.eval", [CLS], {}),
]
