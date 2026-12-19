"""Real circuit tuples, Mul circuits and deterministic random-choice streams."""

from _native_case_types import ST, E, T

X = ST("quantum.XGate", 0)
Y = ST("quantum.YGate", 0)
Z = ST("quantum.ZGate", 0)
CASES = [
    ("random_insert", [(X,), [(Y,), (Z,)], [0, 1]], {}),
    ("random_insert", [(X,), [(Y,), (Z,)], [1, 0]], {}),
    ("random_insert", [(X,), [(Y,), (Z,)], [-1, 0, 4, 1]], {}),
    ("random_insert", [ST("expr.Mul", X, Y), [(Z,)], [1, 0]], {}),
    ("random_insert", [(X,), [(Y,), (Z,)], 17], {}),
    ("random_insert", [(X,), [(Y,), (Z,)], E("Tuple(0, 1)")], {}),
    ("random_insert", [(X,), [(Y,), (Z,)], [0]], {}),
    ("random_insert", [(X,), [(Y,), (Z,)], T("bad seed")], {}),
    ("random_insert", [(X,), []], {}),
    ("random_insert", [None, []], {}),
    ("random_insert", [], {}),
    ("random_insert", [(X,), [(Y,)]], {"bad": True}),
]
