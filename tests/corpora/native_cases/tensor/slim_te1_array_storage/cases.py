from _native_case_types import E

# Constructor/shape/order regressions shared with the standalone array protocol.
CASES = [
    ("NDimArray.__getitem__", [E("MutableDenseNDimArray([[1, 2], [3, 4]])"), (0, 1)], {}),
    ("NDimArray.__getitem__", [E("ImmutableDenseNDimArray([x, y])"), 1], {}),
    ("NDimArray._get_tuple_index", [E("MutableDenseNDimArray([[1, 2], [3, 4]])"), 3], {}),
    ("MutableNDimArray.__setitem__", [E("MutableDenseNDimArray([1, 2])"), 0, 9], {}),
    # tolist / permutedims / derive_by_array cases live in their canonical
    # tensor.py and array_ops5.py API groups (one owning group per operation).
]
