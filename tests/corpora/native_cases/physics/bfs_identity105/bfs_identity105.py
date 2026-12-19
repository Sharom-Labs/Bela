"""Physical one-qubit gate searches returning genuine GateIdentity sets."""

from _native_case_types import ST, T

X = ST("quantum.XGate", 0)
Y = ST("quantum.YGate", 0)
Z = ST("quantum.ZGate", 0)
TG = ST("quantum.TGate", 0)
CASES = [
    ("bfs_identity_search", [[X], 1, 2], {}),
    ("bfs_identity_search", [[X, Y], 1, 2], {}),
    ("bfs_identity_search", [[X, Y, Z], 1, 3], {}),
    ("bfs_identity_search", [[X, Y, Z], 1, 3, True], {}),
    ("bfs_identity_search", [[TG], 1, 8], {}),
    ("bfs_identity_search", [[], 1], {}),
    ("bfs_identity_search", [[X], 1], {}),
    ("bfs_identity_search", [[X], 1, 0], {}),
    ("bfs_identity_search", [[X], 1, -2], {}),
    ("bfs_identity_search", [[X], 1, T("bad")], {}),
    ("bfs_identity_search", [], {}),
    ("bfs_identity_search", [[X], 1], {"bad": True}),
]
