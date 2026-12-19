"""Cases of `DomainMatrix`'s element access and constructors."""

from _native_case_types import (
    DMX,
    D,
    E,
    K,
    M,
    T,
    X,
)

DMK = K("DomainMatrix")
A = DMX([[1, 2], [3, 4]], "ZZ")
B = DMX([[1, 0], [0, 4]], "ZZ")
Q = DMX([[1, 2], [3, 4]], "QQ")
ZZ = D("ZZ")
QQ = D("QQ")
H = X("QQ", "1/2")

CASES = [
    ("DomainMatrix.getitem_sympy", [A, 0, 1], {}),
    ("DomainMatrix.getitem_sympy", [A, -1, -1], {}),
    ("DomainMatrix.getitem_sympy", [Q, 1, 0], {}),
    ("DomainMatrix.getitem_sympy", [A, 2, 0], {}),
    ("DomainMatrix.extract", [A, [1, 0], [1]], {}),
    ("DomainMatrix.extract", [A, [0, 0, -1], [1, 0]], {}),
    ("DomainMatrix.extract", [A, [], [0]], {}),
    ("DomainMatrix.extract", [A, [2], [0]], {}),
    ("DomainMatrix.from_list_flat", [DMK, [1, 2, 3, 4, 5, 6], (2, 3), ZZ], {}),
    ("DomainMatrix.from_list_flat", [DMK, [H, H], (2, 1), QQ], {}),
    ("DomainMatrix.from_list_flat", [DMK, [1, 2, 3], (2, 2), ZZ], {}),
    ("DomainMatrix.to_flat_nz", [B], {}),
    ("DomainMatrix.to_flat_nz", [A], {}),
    ("DomainMatrix.to_flat_nz", [DMX([[0, 0], [0, 0]], "QQ")], {}),
    (
        "DomainMatrix.from_flat_nz",
        [A, [5, 6], (((0, 0), (1, 1)), (2, 2)), ZZ],
        {},
    ),
    (
        "DomainMatrix.from_flat_nz",
        [A, [H, H], (((0, 1), (1, 0)), (2, 3)), QQ],
        {},
    ),
    ("DomainMatrix.from_flat_nz", [A, [5], (((2, 0),), (2, 2)), ZZ], {}),
    ("DomainMatrix.from_dod", [DMK, {0: {1: 2}, 1: {0: 3}}, (2, 2), ZZ], {}),
    ("DomainMatrix.from_dod", [DMK, {0: {0: 0, 2: 5}}, (2, 3), ZZ], {}),
    ("DomainMatrix.from_dod", [DMK, {2: {0: 1}}, (2, 2), ZZ], {}),
    ("DomainMatrix.from_dod", [DMK, {0: {2: 1}}, (2, 2), ZZ], {}),
    ("DomainMatrix.from_dod_like", [A, {0: {1: 7}}], {}),
    ("DomainMatrix.from_dod_like", [A, {1: {1: H}}, QQ], {}),
    ("DomainMatrix.from_dod_like", [A, {1: {0: 9}}], {"domain": ZZ}),
    ("DomainMatrix.from_dok", [DMK, {(0, 1): 2, (1, 0): 3}, (2, 2), ZZ], {}),
    ("DomainMatrix.from_dok", [DMK, {(0, 0): H}, (1, 3), QQ], {}),
    ("DomainMatrix.from_dok", [DMK, {(0, 5): 2}, (2, 2), ZZ], {}),
    ("DomainMatrix.mul_elementwise", [A, B], {}),
    ("DomainMatrix.mul_elementwise", [Q, Q], {}),
    ("DomainMatrix.mul_elementwise", [A, Q], {}),
    ("DomainMatrix.diag", [DMK, [1, 2, 3], ZZ], {}),
    ("DomainMatrix.diag", [DMK, [1, 0, 3], ZZ, (3, 4)], {}),
    ("DomainMatrix.diag", [DMK, [H, H], QQ], {"shape": (2, 2)}),
    ("DomainMatrix.diag", [DMK, [1, 2, 3], ZZ, (2, 2)], {}),
    ("DomainMatrix.zeros", [DMK, (2, 3), ZZ], {}),
    ("DomainMatrix.zeros", [DMK, (1, 1), QQ], {"fmt": T("dense")}),
    ("DomainMatrix.from_list_sympy", [DMK, 2, 2, [[1, 2], [3, 4]]], {}),
    (
        "DomainMatrix.from_list_sympy",
        [DMK, 1, 2, [[E("x"), E("1/2")]]],
        {},
    ),
    (
        "DomainMatrix.from_list_sympy",
        [DMK, 1, 2, [[E("sqrt(2)"), 1]]],
        {"extension": True},
    ),
    ("DomainMatrix.from_list_sympy", [DMK, 2, 2, [[1, 2]]], {}),
    (
        "DomainMatrix.from_dict_sympy",
        [DMK, 2, 2, {0: {0: E("x/2")}, 1: {1: 3}}],
        {},
    ),
    ("DomainMatrix.from_dict_sympy", [DMK, 2, 2, {0: {1: 5}}], {}),
    ("DomainMatrix.from_dict_sympy", [DMK, 2, 2, {2: {0: 1}}], {}),
    ("DomainMatrix.from_dict_sympy", [DMK, 2, 2, {0: {2: 1}}], {}),
    ("DomainMatrix.from_Matrix", [DMK, M("((1, 2), (3, 4))")], {}),
    ("DomainMatrix.from_Matrix", [DMK, M("((1, 0), (x, 1/2))")], {}),
    ("DomainMatrix.from_Matrix", [DMK, M("((1, 0), (0, 4))"), T("dense")], {}),
    (
        "DomainMatrix.from_Matrix",
        [DMK, M("((sqrt(2), 0), (0, 1))")],
        {"extension": True},
    ),
    ("DomainMatrix.get_domain", [DMK, [1, 2, 3]], {}),
    ("DomainMatrix.get_domain", [DMK, [E("1/2"), E("x")]], {}),
    ("DomainMatrix.get_domain", [DMK, [E("1/2"), 3]], {"field": True}),
    ("DomainMatrix.choose_domain", [Q], {}),
    ("DomainMatrix.choose_domain", [DMX([[1, 2], [3, 4]], "ZZ")], {"field": True}),
    ("DomainMatrix.choose_domain", [Q], {}),
    ("DomainMatrix.choose_domain", [DMX([[0.5, 0.0], [0.0, 4.0]], "RR")], {}),
]
