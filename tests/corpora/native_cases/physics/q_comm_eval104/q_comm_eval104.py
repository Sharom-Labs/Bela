"""Real class receiver and operands for quantum commutator canonicalization."""

from _native_case_types import ST, C, E, T

CLS = C("physics.quantum.commutator.Commutator")
A = ST("quantum.Operator", T("A"))
B = ST("quantum.Operator", T("B"))
CASES = [
    ("quantum.Commutator.eval", [CLS, E("0"), A], {}),
    ("quantum.Commutator.eval", [CLS, A, E("0")], {}),
    ("quantum.Commutator.eval", [CLS, A, A], {}),
    ("quantum.Commutator.eval", [CLS, E("x"), A], {}),
    ("quantum.Commutator.eval", [CLS, E("2"), E("3")], {}),
    ("quantum.Commutator.eval", [CLS, A, B], {}),
    ("quantum.Commutator.eval", [CLS, B, A], {}),
    ("quantum.Commutator.eval", [CLS, ST("expr.Mul", E("2"), A), B], {}),
    (
        "quantum.Commutator.eval",
        [CLS, ST("expr.Mul", E("-2"), A), ST("expr.Mul", E("3"), B)],
        {},
    ),
    ("quantum.Commutator.eval", [CLS, None, A], {}),
    ("quantum.Commutator.eval", [CLS, True, True], {}),
    ("quantum.Commutator.eval", [CLS, T("same"), T("same")], {}),
    ("quantum.Commutator.eval", [CLS, E("1"), E("2")], {"bad": True}),
    ("quantum.Commutator.eval", [CLS], {}),
]
