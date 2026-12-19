"""Adjoints of all four explicit array classes and rank boundaries."""

from _native_case_types import AV

CASES = []
for kind in (
    "ImmutableDenseNDimArray",
    "ImmutableSparseNDimArray",
    "MutableDenseNDimArray",
    "MutableSparseNDimArray",
):
    for shape in ((2, 2), (1, 4), (4,), (), (1, 2, 2)):
        data = ("1 + I", "z", "0", "2 - I") if shape else ("I",)
        indices = tuple(range(len(data))) if "Sparse" in kind else None
        CASES.append(("NDimArray.adjoint", [AV(kind, data, shape, indices)], {}))
CASES.extend(
    [
        ("NDimArray.adjoint", [], {}),
        ("NDimArray.adjoint", [AV("ImmutableDenseNDimArray", ("I",), (1, 1)), 1], {}),
        (
            "NDimArray.adjoint",
            [AV("ImmutableDenseNDimArray", ("I",), (1, 1))],
            {"unexpected": 1},
        ),
    ]
)
CASES += [("NDimArray.conjugate", args, kwargs) for _, args, kwargs in CASES]
