"""Owned functional array views across the dense/sparse and mutable families."""

from _native_case_types import AV, K

CASES = []
for kind in (
    "ImmutableDenseNDimArray",
    "ImmutableSparseNDimArray",
    "MutableDenseNDimArray",
    "MutableSparseNDimArray",
):
    sparse = "Sparse" in kind
    array = AV(kind, ("1", "I", "x", "2"), (2, 2), (0, 1, 2, 3) if sparse else None)
    rank1 = AV(kind, ("1", "2"), (2,), (0, 1) if sparse else None)
    for method in ("transpose",):
        CASES.append(("NDimArray." + method, [array], {}))
    CASES.append(("NDimArray.transpose", [rank1], {}))
    base = "SparseNDimArray" if sparse else "DenseNDimArray"
    CASES.extend(
        [
            (base + ".tomatrix", [array], {}),
            (base + ".tomatrix", [rank1], {}),
            (base + ".reshape", [array, 4], {}),
            (base + ".reshape", [array, 1, 2, 2], {}),
            (base + ".reshape", [array, 3, 2], {}),
            (base + ".reshape", [array], {}),
            (base + ".zeros", [K(kind), 2, 3], {}),
        ]
    )
    if not sparse:
        CASES.append((base + ".zeros", [K(kind)], {}))
    conversion = "as_immutable" if kind.startswith("Mutable") else "as_mutable"
    CASES.append((kind + "." + conversion, [array], {}))
