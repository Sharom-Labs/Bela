"""Genuine scalar gate identities and circuit data through all adapters."""

from _native_case_types import ST, T

X = ST("quantum.XGate", 0)
Y = ST("quantum.YGate", 0)
Z = ST("quantum.ZGate", 0)
TG = ST("quantum.TGate", 0)
XX = ST("quantum.GateIdentity", X, X)
YY = ST("quantum.GateIdentity", Y, Y)
XYZ = ST("quantum.GateIdentity", X, Y, Z)
CASES = [
    ("random_reduce", [(X, X, Y), [XX], [0]], {}),
    ("random_reduce", [(X, X, Y, Y), [XX, YY], [1]], {}),
    ("random_reduce", [(Z, Z), [XX, YY], [0, 0]], {}),
    ("random_reduce", [ST("expr.Mul", TG, X, Y, Z), [XYZ], [0] * 6], {}),
    ("random_reduce", [(X, X, Y, Y), [XX, YY], 17], {}),
    ("random_reduce", [(X, X), [XX], [5, -1, 0]], {}),
    ("random_reduce", [(X, X), [XX], T("bad seed")], {}),
    ("random_reduce", [(X, X), [XX], []], {}),
    ("random_reduce", [(X, X), [XX], [0.0]], {}),
    ("random_reduce", [(X,), []], {}),
    ("random_reduce", [None, []], {}),
    ("random_reduce", [(X,), [None], [0]], {}),
    ("random_reduce", [], {}),
    ("random_reduce", [(X,), [XX]], {"bad": True}),
]
