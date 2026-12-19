"""Reviewed `ANP` cases: standalone elements of `K[x]/(mod)`."""

from _native_case_types import ANPV, DMPV, C, D, X

_I = [1, 0, 1]  # x**2 + 1
_S = [1, 0, -2]  # x**2 - 2
_A = ANPV([1, 2], _I, "QQ")
_B = ANPV([3, -1], _I, "QQ")
_H = ANPV(["1/2", "-3/4"], _I, "QQ")
_Z = ANPV([2, 3], _I, "ZZ")
_W = ANPV([5], _I, "ZZ")
_R = ANPV([1, 1], _S, "QQ")
_O = ANPV([], _I, "QQ")
_E = ANPV([1], _I, "QQ")
_UNITS = (_A, _B, _H, _Z, _W, _R, _O, _E)


def _q(values):
    return [X("QQ", str(v)) for v in values]


CASES = [
    ("ANP.new", [C("ANP"), DMPV([1, 2], "QQ"), DMPV(_I, "QQ"), D("QQ")], {}),
    ("ANP.new", [C("ANP"), DMPV([], "ZZ"), DMPV(_S, "ZZ"), D("ZZ")], {}),
    ("ANP.new", [C("ANP"), DMPV([1, 2], "ZZ"), DMPV(_I, "QQ"), D("QQ")], {}),
    ("ANP.new", [C("ANP"), DMPV([1, 2], "QQ"), DMPV(_I, "QQ"), D("ZZ")], {}),
    ("ANP.zero", [C("ANP"), _I, D("ZZ")], {}),
    ("ANP.zero", [C("ANP"), _q(_S), D("QQ")], {}),
    ("ANP.zero", [C("ANP"), DMPV(_I, "QQ"), D("QQ")], {}),
    ("ANP.one", [C("ANP"), _I, D("ZZ")], {}),
    ("ANP.one", [C("ANP"), _q(_S), D("QQ")], {}),
    ("ANP.one", [C("ANP"), DMPV(_S, "QQ"), D("QQ")], {}),
    ("ANP.from_list", [C("ANP"), [1, 2], _I, D("ZZ")], {}),
    ("ANP.from_list", [C("ANP"), [0, 0, 3], _I, D("ZZ")], {}),
    ("ANP.from_list", [C("ANP"), [], _S, D("ZZ")], {}),
    ("ANP.from_list", [C("ANP"), _q(["1/2", 3]), _q(_S), D("QQ")], {}),
    ("ANP.per", [_A, DMPV([7, 8], "QQ")], {}),
    ("ANP.per", [_Z, DMPV([], "ZZ")], {}),
    ("ANP.per", [_A, DMPV([7, 8], "ZZ")], {}),
    ("ANP.convert", [_Z, D("QQ")], {}),
    ("ANP.convert", [_A, D("QQ")], {}),
    ("ANP.convert", [_W, D("ZZ")], {}),
    ("ANP.unify_ANP", [_A, _B], {}),
    ("ANP.unify_ANP", [_A, _Z], {}),
    ("ANP.unify_ANP", [_Z, _H], {}),
    ("ANP.unify_ANP", [_Z, _W], {}),
    ("ANP.unify_ANP", [_A, _R], {}),
    ("ANP.unify_ANP", [_A, 3], {}),
    ("ANP.pow", [_A, 0], {}),
    ("ANP.pow", [_A, 1], {}),
    ("ANP.pow", [_A, 2], {}),
    ("ANP.pow", [_A, 5], {}),
    ("ANP.pow", [_A, -1], {}),
    ("ANP.pow", [_H, -2], {}),
    ("ANP.pow", [_R, -3], {}),
    ("ANP.pow", [_Z, 3], {}),
    ("ANP.pow", [_A, True], {}),
    ("ANP.pow", [_O, 2], {}),
    ("ANP.pow", [_A, 2.0], {}),
]
for _f in _UNITS:
    for _method in (
        "to_DMP",
        "mod_to_DMP",
        "to_dict",
        "to_sympy_dict",
        "to_list",
        "mod_to_list",
        "to_sympy_list",
        "to_tuple",
        "neg",
        "LC",
        "TC",
    ):
        CASES.append((f"ANP.{_method}", [_f], {}))
for _f, _c in (
    (_A, 2),
    (_A, 0),
    (_A, X("QQ", "1/3")),
    (_H, -4),
    (_Z, 2),
    (_Z, 1),
    (_O, 5),
    (_R, X("QQ", "-7/2")),
):
    for _method in ("add_ground", "sub_ground", "mul_ground", "quo_ground"):
        if _method == "sub_ground" and _c == 0:
            # SymPy 1.14's `dup_sub_ground` negates a list for a zero ground.
            continue
        CASES.append((f"ANP.{_method}", [_f, _c], {}))
for _f, _g in (
    (_A, _B),
    (_B, _A),
    (_A, _H),
    (_A, _A),
    (_A, _E),
    (_O, _A),
    (_A, _Z),
    (_Z, _H),
    (_Z, _W),
    (_R, _R),
    (_R, ANPV([2, -3], _S, "QQ")),
    (_A, _R),
    (_A, 3),
):
    for _method in ("add", "sub", "mul"):
        CASES.append((f"ANP.{_method}", [_f, _g], {}))
for _f, _g in (
    (_A, _B),
    (_B, _A),
    (_A, _H),
    (_A, _E),
    (_O, _A),
    (_A, _Z),
    (_R, ANPV([2, -3], _S, "QQ")),
    (_H, ANPV([4], _I, "QQ")),
    (_A, _O),
    (_A, _R),
    (_A, 3),
):
    for _method in ("exquo", "div", "quo", "rem"):
        CASES.append((f"ANP.{_method}", [_f, _g], {}))

CASES += [
    ("init_normal_ANP", [[1, 2], _I, D("QQ")], {}),
    ("init_normal_ANP", [[0, 0, 3], _S, D("ZZ")], {}),
    ("init_normal_ANP", [[], _I, D("QQ")], {}),
    ("init_normal_ANP", [_q(["1/2", 3]), _q(_S), D("QQ")], {}),
    ("init_normal_ANP", [[5], [1, 0, 0, -2], D("ZZ")], {}),
]
