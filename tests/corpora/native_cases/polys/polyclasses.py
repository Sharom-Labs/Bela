"""Reviewed dense-polynomial object cases, not anonymous dense-list helpers."""

from _native_case_types import DMPV, C, D, E, T

CASES = []
for _domain in ("ZZ", "QQ"):
    for _level, _rep, _other in (
        (1, [[True, 2], [3]], [[1]]),
        (2, [[[True, 2]], [[3]]], [[[1]]]),
    ):
        for _method in (
            "add",
            "sub",
            "mul",
            "neg",
            "abs",
            "sqr",
            "pow",
            "add_ground",
            "sub_ground",
            "mul_ground",
        ):
            _args = (
                [DMPV(_other, _domain, lev=_level, raw=True)]
                if _method in ("add", "sub", "mul")
                else [3]
                if _method == "pow"
                else [2]
                if _method.endswith("ground")
                else []
            )
            CASES.append(
                (
                    "DMP." + _method,
                    [DMPV(_rep, _domain, lev=_level, raw=True), *_args],
                    {},
                )
            )
# Auxiliary slot entries are outside the original eligible cohort. They retire
# adapter operand-selection policy; their registration earns no milestone credit.
for _slot in (
    "__add__",
    "__sub__",
    "__mul__",
    "__truediv__",
    "__floordiv__",
    "__radd__",
    "__rmul__",
):
    for _g in (2, DMPV([1]), T("unsupported"), E("unsupported")):
        CASES.append(("DMP." + _slot, [DMPV([2, 4]), _g], {}))
for _method in ("__eq__", "__ne__", "_strict_eq"):
    for _g in (DMPV([1, 2]), DMPV([1, 2], "QQ"), DMPV([[1]], lev=1), T("other")):
        CASES.append(("DMP." + _method, [DMPV([1, 2]), _g], {}))
CASES.append(("DMP.__ne__", [DMPV([1, 2])], {}))
CASES.append(("DMP.__ne__", [DMPV([1, 2]), 2], {"value": 3}))

for _method in ("diff", "integrate"):
    for _f in (DMPV([1, 2, 3], "QQ"), DMPV([[1, 2], [3]], lev=1)):
        for _kw in ({}, {"m": 2}, {"m": -1}, {"j": 5}, {"m": 0.5}):
            CASES.append(("DMP." + _method, [_f], _kw))
for _method in ("degree", "eval"):
    for _f in (DMPV([1, 2]), DMPV([]), DMPV([[1, 2], [3]], lev=1)):
        for _j in (0, 1, -1):
            CASES.append(
                ("DMP." + _method, [_f] + ([2] if _method == "eval" else []), {"j": _j})
            )
for _method, _tail in (
    ("nth", [0]),
    ("pow", [3]),
    ("shift", [2]),
    ("shift_list", [[1]]),
    ("trunc", [3]),
    ("revert", [3]),
    ("permute", [[0]]),
    ("slice", [0, 2]),
):
    for _f in (DMPV([1, 2, 3]), DMPV([1, 1], "QQ"), DMPV([])):
        CASES.append(("DMP." + _method, [_f, *_tail], {}))
CASES.append(("DMP.nth", [DMPV([[1, 2], [3]], lev=1), 1, 1], {}))
CASES.append(("DMP.pow", [DMPV([1, 2]), -1], {}))
CASES.append(("DMP.transform", [DMPV([1, 2, 3]), DMPV([1, 1]), DMPV([1, -1])], {}))
for _method in ("from_list", "from_sympy_list"):
    for _rep, _lev, _dom in (
        ([1, 2], 0, "ZZ"),
        ([E("1/2"), 1], 0, "QQ"),
        ([[1, 2], [3]], 1, "ZZ"),
    ):
        CASES.append(("DMP." + _method, [C("DMP"), _rep, _lev, D(_dom)], {}))
for _rep, _lev, _dom in (
    ([E("1"), E("2")], 0, "ZZ"),
    ([E("1/2"), E("1")], 0, "QQ"),
    ([[E("1"), E("2")], [E("3")]], 1, "ZZ"),
):
    CASES.append(("DMP.from_sympy_list", [C("DMP"), _rep, _lev, D(_dom)], {}))
for _method in ("zero", "one"):
    for _lev in (0, 1):
        CASES.append(("DMP." + _method, [C("DMP"), _lev, D("QQ")], {}))
CASES.append(("DMP.from_dict", [C("DMP"), {(2,): 1, (0,): 2}, 0, D("ZZ")], {}))
CASES.append(("DMP.from_dict", [C("DMP"), {(1, 1): 1, (0, 0): 2}, 1, D("QQ")], {}))
CASES.append(
    ("DMP.from_monoms_coeffs", [C("DMP"), [(2,), (0,)], [1, 2], 0, D("ZZ")], {})
)
for _method in ("terms", "coeffs", "monoms"):
    for _order in (None, "lex", "grlex", "grevlex"):
        CASES.append(
            (
                "DMP." + _method,
                [DMPV([[1, 2], [3, 0, 4]], lev=1)],
                {"order": None if _order is None else T(_order)},
            )
        )
for _method in ("eq", "ne"):
    for _strict in (False, True):
        for _g in (DMPV([1, 2]), DMPV([1, 2], "QQ"), DMPV([[1]], lev=1), 2):
            CASES.append(("DMP." + _method, [DMPV([1, 2]), _g], {"strict": _strict}))
for _method in ("resultant", "discriminant", "clear_denoms"):
    for _f in (
        DMPV([1, 0, -2]),
        DMPV(["1/2", "1/3"], "QQ"),
        DMPV([[1], [2, 0], [1, 0, 0]], lev=1),
    ):
        _args = [_f] + (
            [DMPV([[1], [1, 0]], lev=1) if _f.lev else DMPV([1, -1])]
            if _method == "resultant"
            else []
        )
        CASES.append(("DMP." + _method, _args, {}))
CASES.append(("DMP.resultant", [DMPV([1, 0, -2]), DMPV([1, -1])], {"includePRS": True}))
for _method in ("lift", "norm", "sqf_norm"):
    CASES.append(("DMP." + _method, [DMPV([1, "sqrt(2)"], "QQ<sqrt(2)>")], {}))
    CASES.append(("DMP." + _method, [DMPV([1, 2])], {}))
CASES.append(("DMP.inject", [DMPV(["x + 1", "x**2"], "ZZ[x]")], {}))
CASES.append(("DMP.inject", [DMPV([1, 2])], {}))
CASES.append(("DMP.eject", [DMPV([[1], [1, 0]], lev=1), D("ZZ[x]")], {}))
CASES.append(("DMP.eject", [DMPV([[1], [1, 0]], lev=1), D("ZZ")], {}))
for _s in (0, 1, -1, 5):
    CASES.append(("DMP.homogenize", [DMPV([1, 0, 2]), _s], {}))
for _method in (
    "cauchy_upper_bound",
    "cauchy_lower_bound",
    "mignotte_sep_bound_squared",
    "count_real_roots",
    "count_complex_roots",
    "intervals",
):
    for _f in (DMPV([1, 0, -2]), DMPV([1, 0, 1], "QQ"), DMPV([])):
        CASES.append(("DMP." + _method, [_f], {}))
for _all in (False, True):
    for _sqf in (False, True):
        CASES.append(
            (
                "DMP.intervals",
                [DMPV([1, 0, -2])],
                {"all": _all, "sqf": _sqf, "fast": True},
            )
        )
CASES.append(("DMP.refine_root", [DMPV([1, 0, -2]), 1, 2], {"steps": 2}))
CASES.append(("DMP.refine_root", [DMPV([1, 0, -2]), 2, 3], {}))
CASES.append(("DMP.intervals", [DMPV([[1]], lev=1)], {}))
CASES.append(("DMP.refine_root", [DMPV([[1]], lev=1), 1, 2], {}))
for _method in (
    "pquo",
    "prem",
    "quo",
    "rem",
    "pexquo",
    "exquo",
    "pdiv",
    "div",
    "gcd",
    "lcm",
    "cofactors",
    "compose",
    "subresultants",
    "half_gcdex",
    "gcdex",
    "invert",
    "cancel",
):
    for _f, _g in (
        (DMPV([1, 0, -1]), DMPV([1, -1])),
        (DMPV([1, 0, 1], "QQ"), DMPV([1, -1], "QQ")),
        (DMPV([[1], [2, 0], [1, 0, 0]], lev=1), DMPV([[1], [1, 0]], lev=1)),
        (DMPV([1, 2]), DMPV([])),
    ):
        CASES.append(("DMP." + _method, [_f, _g], {}))
CASES.append(("DMP.cancel", [DMPV([2, 0, -2]), DMPV([4, -4])], {"include": False}))
for _method in (
    "monic",
    "content",
    "primitive",
    "sqf_part",
    "factor_list",
    "factor_list_include",
    "decompose",
    "sturm",
    "gff_list",
    "to_best",
    "to_ring",
    "to_field",
    "to_exact",
    "sqf_list",
    "sqf_list_include",
):
    for _f in (
        DMPV([2, 0, -2]),
        DMPV([1, 0, -1], "QQ"),
        DMPV([[1], [2, 0], [1, 0, 0]], lev=1),
        DMPV([]),
    ):
        CASES.append(("DMP." + _method, [_f], {}))
for _method in ("sqf_list", "sqf_list_include"):
    CASES.append(("DMP." + _method, [DMPV([1, 2, 1])], {"all": True}))
for _method in (
    "LC",
    "TC",
    "neg",
    "abs",
    "sqr",
    "to_list",
    "to_tuple",
    "all_coeffs",
    "all_monoms",
    "all_terms",
    "to_dict",
    "to_sympy_dict",
    "to_sympy_list",
    "max_norm",
    "l1_norm",
    "l2_norm_squared",
    "ground_new",
):
    _args = [DMPV([1, True, 2], "QQ", raw=True)]
    if _method == "ground_new":
        _args.append(2)
    CASES.append(("DMP." + _method, _args, {}))
for _method in ("add", "sub", "mul"):
    CASES.append(
        (
            "DMP." + _method,
            [DMPV([1, True, 2], "QQ", raw=True), DMPV([2, 1], "QQ", raw=True)],
            {},
        )
    )
CASES.append(("DMP.new", [C("DMP"), [1, True, 2], D("QQ"), 0], {}))
for _method in (
    "LC",
    "TC",
    "max_norm",
    "l1_norm",
    "l2_norm_squared",
    "to_tuple",
    "to_sympy_list",
    "to_dict",
    "to_sympy_dict",
    "all_coeffs",
    "all_monoms",
    "all_terms",
    "degree_list",
    "total_degree",
    "homogeneous_order",
    "exclude",
    "deflate",
    "terms_gcd",
):
    for _f in (
        DMPV([1, 0, -2]),
        DMPV([]),
        DMPV(["1/2", -1], dom="QQ"),
        DMPV([[1, 0], [], [2]], lev=1),
    ):
        CASES.append(("DMP." + _method, [_f], {}))
for _method in ("to_dict", "to_sympy_dict"):
    CASES.append(("DMP." + _method, [DMPV([])], {"zero": True}))
for _method in (
    "add_ground",
    "sub_ground",
    "mul_ground",
    "quo_ground",
    "exquo_ground",
    "ground_new",
):
    for _f, _c in (
        (DMPV([2, 4]), 2),
        (DMPV([1, 2]), 2),
        (DMPV([[2], [4]], lev=1), 2),
        (DMPV(["1/2", 1], dom="QQ"), 2),
        (DMPV([1, 2]), 0),
    ):
        CASES.append(("DMP." + _method, [_f, _c], {}))
for _method in ("add", "sub", "mul", "unify_DMP"):
    for _f, _g in (
        (DMPV([1, 2]), DMPV([2, 1])),
        (DMPV([[1, 2], [3]], lev=1), DMPV([[2], [1, 0]], lev=1)),
        (DMPV([1, 2]), DMPV(["1/2", 1], dom="QQ")),
        (DMPV([1, 2]), DMPV([[1]], lev=1)),
    ):
        CASES.append(("DMP." + _method, [_f, _g], {}))
for _method in ("neg", "abs", "sqr", "to_list"):
    for _f in (DMPV([1, -2]), DMPV([], lev=0), DMPV([[1, -2], [3]], lev=1)):
        CASES.append(("DMP." + _method, [_f], {}))
for _domain in ("ZZ", "QQ"):
    CASES.append(("DMP.convert", [DMPV([1, 2]), D(_domain)], {}))
for _rep, _level in (([1, 2], 0), ([0, 1], 0), ([[1, 2], [3]], 1)):
    CASES.append(("DMP.new", [C("DMP"), _rep, D("ZZ"), _level], {}))

for _domain in ("ZZ", "QQ"):
    for _rep in ([[True, 2], [3]], [[], [False]], []):
        for _method in ("max_norm", "l1_norm", "l2_norm_squared"):
            CASES.append(("DMP." + _method, [DMPV(_rep, _domain, lev=1, raw=True)], {}))

for _domain in ("ZZ", "QQ"):
    for _level, _rep in ((1, [[True, 2], [3]]), (2, [[[True, 2]], [[3]]])):
        for _j in range(_level + 1):
            for _parameter in (0, 2):
                for _method in ("diff", "eval"):
                    CASES.append(
                        (
                            "DMP." + _method,
                            [DMPV(_rep, _domain, lev=_level, raw=True), _parameter, _j],
                            {},
                        )
                    )

for _domain in ("ZZ", "QQ"):
    for _level, _rep in (
        (0, [True, 1]),
        (1, [[True, 2], [3]]),
        (2, [[[True, 2]], [[3]]]),
    ):
        for _j in range(_level + 1):
            for _order in (0, 2):
                CASES.append(
                    (
                        "DMP.integrate",
                        [DMPV(_rep, _domain, lev=_level, raw=True), _order, _j],
                        {},
                    )
                )

for _level, _rep in (
    (0, (True, 2)),
    (0, ()),
    (1, ((True, 2), (3,))),
    (1, ([True, 2], [3])),
    (1, [(True, 2), (3,)]),
    (2, (([True, 2],), ([3],))),
):
    for _method in ("to_list", "to_tuple", "LC", "TC", "to_dict"):
        CASES.append(("DMP." + _method, [DMPV(_rep, "ZZ", lev=_level, raw=True)], {}))
    if _level == 0:
        for _method in ("all_coeffs", "all_terms", "all_monoms"):
            CASES.append(("DMP." + _method, [DMPV(_rep, "ZZ", lev=0, raw=True)], {}))

for _domain in ("ZZ", "QQ"):
    for _level, _rep in (
        (0, (True, 2)),
        (0, []),
        (1, ((True, 2), (3,))),
        (2, [[[1, 2]], [[3]]]),
    ):
        for _method in ("__repr__", "__getnewargs__"):
            CASES.append(
                ("DMP." + _method, [DMPV(_rep, _domain, lev=_level, raw=True)], {})
            )
for _method in ("__repr__", "__getnewargs__"):
    CASES.append(("DMP." + _method, [DMPV([1, 2], "QQ")], {}))

for _domain in ("ZZ", "QQ"):
    for _level, _rep in (
        (0, []),
        (0, ()),
        (0, [False]),
        (0, [True, 2]),
        (1, [[]]),
        (1, ((),)),
        (1, [[False]]),
        (1, []),
        (2, [[[]]]),
        (2, [[[1]]]),
    ):
        CASES.append(("DMP.__bool__", [DMPV(_rep, _domain, lev=_level, raw=True)], {}))

for _method in ("__lt__", "__le__", "__gt__", "__ge__"):
    for _level, _left, _right in (
        (0, [1, 2], [1, 3]),
        (0, [1], [1, 0]),
        (0, [], []),
        (1, [[1], [2]], [[1], [3]]),
    ):
        for _raw in (False, True):
            CASES.append(
                (
                    "DMP." + _method,
                    [
                        DMPV(_left, "ZZ", lev=_level, raw=_raw),
                        DMPV(_right, "QQ", lev=_level, raw=_raw),
                    ],
                    {},
                )
            )
for _method in ("__lt__", "__le__", "__gt__", "__ge__"):
    CASES.append(
        ("DMP." + _method, [DMPV([1, 0.5], "QQ", raw=True), DMPV([1, 0.75], "QQ")], {})
    )
for _method in ("__lt__", "__le__", "__gt__", "__ge__"):
    CASES.append(
        (
            "DMP." + _method,
            [DMPV([2**53 + 1], "QQ", raw=True), DMPV([float(2**53)], "QQ", raw=True)],
            {},
        )
    )

for _domain in ("ZZ_I", "QQ_I"):
    for _method in ("__lt__", "__le__", "__gt__", "__ge__"):
        for _equal in (False, True):
            CASES.append(
                (
                    "DMP." + _method,
                    [DMPV([1, 2], _domain), DMPV([1, 2 if _equal else 3], _domain)],
                    {},
                )
            )
for _method in ("__lt__", "__gt__"):
    CASES.append(
        (
            "DMP." + _method,
            [DMPV([E("100+I/2")], "QQ_I"), DMPV([E("-100+3*I/4")], "QQ_I")],
            {},
        )
    )

for _domain in ("RR", "CC"):
    for _method in ("__lt__", "__le__", "__gt__", "__ge__"):
        for _equal in (False, True):
            CASES.append(
                (
                    "DMP." + _method,
                    [DMPV([1, 2], _domain), DMPV([1, 2 if _equal else 3], _domain)],
                    {},
                )
            )
for _method in ("__lt__", "__le__", "__gt__", "__ge__"):
    CASES.append(
        ("DMP." + _method, [DMPV([1, 0.5], "RR", raw=True), DMPV([1, 0.75], "RR")], {})
    )

# ``DMP_Python`` defines these itself in SymPy; each shares the base
# method's first cases, called on the backend's own instances.
_BACKEND_METHODS = frozenset(
    [
        "ground_new",
        "to_list",
        "to_tuple",
        "deflate",
        "inject",
        "eject",
        "terms_gcd",
        "abs",
        "neg",
        "sqr",
        "degree_list",
        "total_degree",
        "LC",
        "TC",
        "max_norm",
        "l1_norm",
        "l2_norm_squared",
        "clear_denoms",
        "discriminant",
        "monic",
        "content",
        "primitive",
        "norm",
        "sqf_norm",
        "sqf_part",
        "sqf_list",
        "sqf_list_include",
        "factor_list",
        "factor_list_include",
        "count_real_roots",
        "count_complex_roots",
    ]
)
_taken = {}
for _op, _args, _kw in list(CASES):
    _class, _, _method = _op.partition(".")
    if _class == "DMP" and _method in _BACKEND_METHODS:
        _taken[_method] = _taken.get(_method, 0) + 1
        if _taken[_method] <= 4:
            CASES.append(("DMP_Python." + _method, _args, _kw))
for _f, _rep in (
    (DMPV([1, 2]), [3, 4, 5]),
    (DMPV([1, 2]), []),
    (DMPV([[1], [2, 3]], lev=1), [[4, 5], [6]]),
):
    CASES.append(("DMP_Python.per", [_f, _rep], {}))

# Live source descriptor controls added with the holonomic dependencies.
for _protocol22_operation in ["DMP.__add__", "DMP.__mul__"]:
    for _protocol22_other in [DMPV([2, -1], "QQ"), 2, E("1/2"), E("x")]:
        CASES.append(
            (_protocol22_operation, [DMPV([1, 2, 3], "QQ"), _protocol22_other], {})
        )
