"""Reviewed shared-API cases: polys/dense/tools."""

from _native_case_types import (
    D,
    X,
)

CASES = [
    ("dup_integrate", [[1, 2, 3], 1, D("QQ")], {}),
    ("dup_integrate", [[1, 2, 3], 2, D("QQ")], {}),
    ("dmp_integrate_in", [[[1, 2], [3]], 1, 1, 1, D("QQ")], {}),
    ("dmp_integrate_in", [[[1, 2], [3]], 1, 2, 1, D("QQ")], {}),
    ("dup_diff", [[1, 2, 3], 1, D("ZZ")], {}),
    ("dmp_diff_in", [[[1, 2], [3]], 1, 1, 1, D("ZZ")], {}),
    ("dup_eval", [[1, 2, 3], 2, D("ZZ")], {}),
    ("dmp_eval", [[[1, 2], [3]], 2, 1, D("ZZ")], {}),
    ("dmp_eval_in", [[[1, 2], [3]], 2, 1, 1, D("ZZ")], {}),
    ("dmp_eval_tail", [[[1, 2], [3]], [2], 1, D("ZZ")], {}),
    ("dmp_diff_eval_in", [[[1, 2], [3]], 1, 2, 0, 1, D("ZZ")], {}),
    ("dup_trunc", [[2, 3, 5, 7], 3, D("ZZ")], {}),
    ("dmp_ground_trunc", [[[2, 3], [5, 7]], 3, 1, D("ZZ")], {}),
    ("dup_monic", [[3, 6, 9], D("ZZ")], {}),
    ("dup_monic", [[3, 6, 8], D("ZZ")], {}),
    ("dup_monic", [[3, 6, 8], D("QQ")], {}),
    ("dup_content", [[6, 8, 12], D("ZZ")], {}),
    ("dmp_ground_content", [[[2, 6], [4, 12]], 1, D("ZZ")], {}),
    ("dup_primitive", [[6, 8, 12], D("ZZ")], {}),
    ("dmp_ground_primitive", [[[2, 6], [4, 12]], 1, D("ZZ")], {}),
    ("dup_extract", [[6, 8, 12], [4, 2], D("ZZ")], {}),
    ("dup_real_imag", [[1, 1, 1], D("ZZ")], {}),
    ("dup_real_imag", [[1, 1, 1], D("RR")], {}),
    ("dup_mirror", [[1, 2, -4, 2], D("ZZ")], {}),
    ("dup_scale", [[1, -2, 1], 2, D("ZZ")], {}),
    ("dup_shift", [[1, -2, 1], 2, D("ZZ")], {}),
    ("dmp_shift", [[[1, 1], [2]], [1, 2], 1, D("ZZ")], {}),
    ("dup_transform", [[1, -2, 1], [1, 0, 1], [1, -1], D("ZZ")], {}),
    ("dup_compose", [[1, 1, 0], [1, -1], D("ZZ")], {}),
    ("dmp_compose", [[[1], [1], []], [[1], [-1]], 1, D("ZZ")], {}),
    ("dup_decompose", [[1, -4, 8, -8, 4], D("ZZ")], {}),
    ("dup_sign_variations", [[1, 0, -1, -1, 1], D("ZZ")], {}),
    ("dup_clear_denoms", [[X("QQ", "1/2"), X("QQ", "1/3")], D("QQ")], {}),
    ("dup_clear_denoms", [[X("QQ", "1/2"), X("QQ", "1/3")], D("QQ"), D("ZZ")], {}),
    (
        "dup_clear_denoms",
        [[X("QQ", "1/2"), X("QQ", "1/3")], D("QQ"), D("ZZ")],
        {"convert": True},
    ),
    ("dmp_clear_denoms", [[[X("QQ", "1/2")], [X("QQ", "1/3")]], 1, D("QQ")], {}),
    ("dup_revert", [[X("QQ", "1"), X("QQ", "1"), X("QQ", "1")], 4, D("QQ")], {}),
    ("dup_revert", [[1, 1, 0], 4, D("QQ")], {}),
    ("dmp_revert", [[[1, 1]], 4, 1, D("QQ")], {}),
    ("dup_eval", [[1, 2, 3], 0, D("ZZ")], {}),
    ("dup_eval", [[1, 2, 3], -2, D("ZZ")], {}),
    ("dup_eval", [[1, 0, 0, 0, 0], 100000, D("ZZ")], {}),
    ("dup_diff", [[1, 2, 3, 4], 1, D("ZZ")], {}),
    ("dup_diff", [[1, 2, 3, 4], 3, D("ZZ")], {}),
    ("dup_diff", [[1, 2, 3, 4], 5, D("ZZ")], {}),
    ("dup_diff", [[1, 2, 3, 4], 0, D("ZZ")], {}),
    ("dup_eval", [[1, 2, 3], 2, D("QQ")], {}),
    ("dup_eval", [[1, 2, 3], 0, D("QQ")], {}),
    ("dup_eval", [[1, 2, True], 0, D("ZZ")], {}),
    ("dup_eval", [[True, 2, 3], 2, D("ZZ")], {}),
    ("dup_diff", [[1, 2, 3], 1, D("QQ")], {}),
    ("dup_diff", [[1, 2, 3, 4], 2, D("QQ")], {}),
    ("dup_diff", [[True, 2, 3], 1, D("ZZ")], {}),
    ("dup_diff", [(1, 2, 3), 0, D("ZZ")], {}),
    ("dup_diff", [[1, 2], 3, D("QQ")], {}),
    # dup_eval over QQ of a float point: PythonMPQ refuses it (C too)
    ("dup_eval", [[1], 0.5, D("QQ")], {}),
    ("dup_eval", [[1, 2], 0.5, D("QQ")], {}),
    ("dup_eval", [[1, 2], 0.5, D("ZZ")], {}),
    ("dup_eval", [[], 0.5, D("QQ")], {}),
]

for _domain in ("ZZ", "QQ"):
    for _level, _rep in ((1, [[True, 2], [3]]), (2, [[[True, 2]], [[3]]])):
        for _j in range(_level + 1):
            for _parameter in (0, 2):
                for _method in ("diff", "eval"):
                    CASES.append(
                        (
                            "dmp_" + _method + "_in",
                            [_rep, _parameter, _j, _level, D(_domain)],
                            {},
                        )
                    )
                    if _j == 0:
                        CASES.append(
                            (
                                "dmp_" + _method,
                                [_rep, _parameter, _level, D(_domain)],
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
                    ("dmp_integrate_in", [_rep, _order, _j, _level, D(_domain)], {})
                )
                if _j == 0:
                    CASES.append(
                        ("dmp_integrate", [_rep, _order, _level, D(_domain)], {})
                    )
                    if _level == 0:
                        CASES.append(("dup_integrate", [_rep, _order, D(_domain)], {}))
