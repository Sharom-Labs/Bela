"""Public continued-fraction kernels and their sparse-ring method adapters."""

from _native_case_types import RG, D, E, X

CASES = []
roots = [
    ("x**2-2", [1, 0, -2]),
    ("x**3-7*x+6", [1, 0, -7, 6]),
    ("x**2+1", [1, 0, 1]),
    ("x-25", [1, -25]),
]
for expr, f in roots:
    for fast in (False, True):
        for name in (
            "dup_inner_isolate_real_roots",
            "dup_inner_isolate_positive_roots",
            "dup_inner_isolate_negative_roots",
        ):
            CASES.append((name, [f, D("ZZ")], {"fast": fast}))
            CASES.append(
                ("IPolys." + name, [RG("ZZ[x]"), X("ZZ[x]", expr)], {"fast": fast})
            )
        for name in (
            "dup_inner_isolate_positive_roots",
            "dup_inner_isolate_negative_roots",
        ):
            for kw in (
                {"mobius": True},
                {"eps": E("1/10")},
                {"inf": -3, "sup": 3, "mobius": True},
                {"inf": 0, "sup": 0},
            ):
                CASES.append((name, [f, D("ZZ")], dict(kw, fast=fast)))
                CASES.append(
                    (
                        "IPolys." + name,
                        [RG("ZZ[x]"), X("ZZ[x]", expr)],
                        dict(kw, fast=fast),
                    )
                )
for m in ((1, 0, 0, 1), (1, 2, 1, 1), (2, 2, 1, 1)):
    for fast in (False, True):
        CASES.append(
            ("dup_step_refine_real_root", [[1, 0, -2], m, D("ZZ")], {"fast": fast})
        )
        CASES.append(
            (
                "IPolys.dup_step_refine_real_root",
                [RG("ZZ[x]"), X("ZZ[x]", "x**2-2"), m],
                {"fast": fast},
            )
        )
for m in ((1, 0, 0, 1), (1, 2, 1, 1), (E("1"), E("2"))):
    for kw in (
        {},
        {"steps": 1},
        {"steps": -2},
        {"steps": 3, "mobius": True},
        {"eps": E("1/100")},
        {"disjoint": E("3/2")},
        {"steps": 0, "eps": E("1/10"), "mobius": True},
    ):
        CASES.append(("dup_inner_refine_real_root", [[1, 0, -2], m, D("ZZ")], kw))
        CASES.append(
            (
                "IPolys.dup_inner_refine_real_root",
                [RG("ZZ[x]"), X("ZZ[x]", "x**2-2"), m],
                kw,
            )
        )
for s, t in ((1, 2), (-2, -1), (2, 3)):
    for kw in ({}, {"steps": 2}, {"eps": E("1/100"), "steps": 2}):
        CASES.append(("dup_outer_refine_real_root", [[1, 0, -2], s, t, D("ZZ")], kw))
        CASES.append(
            (
                "IPolys.dup_outer_refine_real_root",
                [RG("ZZ[x]"), X("ZZ[x]", "x**2-2"), s, t],
                kw,
            )
        )
for name in (
    "dup_inner_isolate_real_roots",
    "dup_inner_isolate_positive_roots",
    "dup_inner_isolate_negative_roots",
):
    for f in ([], [1], [1, 0, 1], [1, 0, -2]):
        CASES.append((name, [f, D("QQ")], {}))
CASES.append(("dup_step_refine_real_root", [[1, 0, -2], (1, 0, 0, 1), D("QQ")], {}))

for kw in ({}, {"steps": 0, "disjoint": 3, "mobius": True}, {"eps": 2, "mobius": True}):
    CASES.append(
        ("dup_inner_refine_real_root", [[1, 0, -2], (1, 2, 1, 1), D("QQ")], kw)
    )
CASES.append(
    (
        "dup_step_refine_real_root",
        [
            [
                X("QQ", "1/2"),
                X("QQ", "1"),
                X("QQ", "1/2"),
            ],
            (1, 0, 0, 1),
            D("QQ"),
        ],
        {},
    )
)
for kw in ({}, {"steps": 0}, {"eps": 2}):
    CASES.append(("dup_outer_refine_real_root", [[1, 0, -2], 1, 2, D("QQ")], kw))
