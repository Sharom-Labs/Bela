"""Second-quantization kernels with genuine operator/state receivers."""

from _native_case_types import ST, C, E, T


def S(name, *args):
    return ST("secondquant." + name, *args)


def mul(*args):
    return ST("expr.Mul", *args)


B = S("AnnihilateBoson", 0)
BD = S("CreateBoson", 0)
F = S("AnnihilateFermion", E("p"))
FD = S("CreateFermion", E("q"))
BK = S("FockStateBosonKet", (2,))
CASES = [
    (
        "InnerProduct.eval",
        [C("secondquant.InnerProduct"), S("FockStateBosonBra", (2,)), BK],
        {},
    ),
    (
        "InnerProduct.eval",
        [C("secondquant.InnerProduct"), S("FockStateBosonKet", (2, 8)), BK],
        {},
    ),
    (
        "InnerProduct.eval",
        [C("secondquant.InnerProduct"), S("FockStateBosonBra", (3,)), BK],
        {},
    ),
    ("InnerProduct.eval", [C("secondquant.InnerProduct"), B, E("x")], {}),
    ("InnerProduct.eval", [C("secondquant.InnerProduct"), B, BK], {}),
    (
        "AnnihilateFermion.apply_operator",
        [S("AnnihilateFermion", 1), S("FockStateFermionKet", (1,))],
        {},
    ),
    (
        "CreateFermion.apply_operator",
        [S("CreateFermion", 2), S("FockStateFermionKet", (1,))],
        {},
    ),
    (
        "AnnihilateFermion.apply_operator",
        [S("CreateFermion", 1), S("FockStateFermionKet", (1,))],
        {},
    ),
    ("AnnihilateBoson.apply_operator", [B, BK], {}),
    ("CreateBoson.apply_operator", [BD, BK], {}),
    ("AnnihilateBoson.apply_operator", [BD, BK], {}),
    ("apply_operators", [mul(B, BK)], {}),
    ("apply_operators", [3], {}),
    ("evaluate_deltas", [E("KroneckerDelta(i,j)*f(i,j)")], {}),
    ("evaluate_deltas", [T("untouched")], {}),
    ("contraction", [F, FD], {}),
    ("contraction", [B, FD], {}),
    ("contraction", [1, T("not an operator")], {}),
    (
        "PermutationOperator.get_permuted",
        [S("PermutationOperator", E("i"), E("j")), E("i*j")],
        {},
    ),
]
