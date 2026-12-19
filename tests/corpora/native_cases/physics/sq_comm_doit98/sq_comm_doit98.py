"""Genuine two-body fermionic commutators, not commutator-shaped stand-ins."""

from _native_case_types import ST, E

P = E("p")
Q = E("q")


def fermion(kind, index):
    return ST("secondquant." + kind, index)


LEFT = ST("expr.Mul", fermion("AnnihilateFermion", P), fermion("AnnihilateFermion", Q))
RIGHT = ST("expr.Mul", fermion("CreateFermion", P), fermion("CreateFermion", Q))
COMM = ST("secondquant.Commutator", LEFT, RIGHT)
CASES = [
    ("Commutator.doit", [COMM], {}),
    ("Commutator.doit", [COMM], {"wicks": True}),
    ("Commutator.doit", [COMM], {"wicks": True, "remove_brackets": False}),
    ("Commutator.doit", [COMM], {"wicks": False, "unused": 1}),
    ("Commutator.doit", [COMM], {"deep": False}),
    ("Commutator.doit", [COMM], {"wicks": True, "deep": False}),
    ("Commutator.doit", [E("c")], {"wicks": True}),
    ("Commutator.doit", [None], {}),
    ("Commutator.doit", [], {}),
]
