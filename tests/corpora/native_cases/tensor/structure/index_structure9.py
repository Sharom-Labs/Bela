"""General object index fields and checked mathematical tensor nodes."""

from _native_case_types import ST, E

L = ST("tensor.tensor.TensorIndexType", E("Lorentz"), E("L"), 3)
i = ST("tensor.tensor.TensorIndex", E("i"), L)
j = ST("tensor.tensor.TensorIndex", E("j"), L)
nj = ST("tensor.tensor.TensorIndex", E("j"), L, False)
obj = ST(
    "_obj_construct",
    "sympy.tensor.tensor._IndexStructure",
    [(i, 0)],
    [(1, 2)],
    [L] * 3,
    [i, j, nj],
)
CASES = [
    ("_IndexStructure.from_indices", [i, j, nj], {}),
    ("_IndexStructure.from_indices", [], {}),
    ("_IndexStructure._free_dum_from_indices", [i, j, nj], {}),
    ("_IndexStructure._free_dum_from_indices", [i, i], {}),
    ("_IndexStructure._free_dum_from_indices", [nj, nj], {}),
    ("_IndexStructure._replace_dummy_names", [[i, j, nj], [(i, 0)], [(1, 2)]], {}),
    (
        "_IndexStructure.generate_indices_from_free_dum_index_types",
        [[(i, 0)], [(1, 2)], [L] * 3],
        {},
    ),
]
for method in [
    "get_indices",
    "get_free_indices",
    "__str__",
    "__repr__",
    "_get_sorted_free_indices_for_canon",
    "_get_sorted_dum_indices_for_canon",
    "_get_lexicographically_sorted_index_types",
    "_get_lexicographically_sorted_indices",
    "indices_canon_args",
]:
    CASES.append(("_IndexStructure." + method, [obj], {}))
CASES.append(("_IndexStructure.perm2tensor", [obj, [0, 1, 2, 3, 4]], {}))
