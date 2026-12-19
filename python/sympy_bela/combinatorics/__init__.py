"""Combinatorial objects backed by Rust, imported by logical family on demand.

Importing permutations must not also construct all five regular polyhedra or
load unrelated group algorithms. Public exports keep their original identity.
"""

from importlib import import_module as _import_module

_EXPORTS = {
    "free_group": "free_groups",
    "alternating": "generators",
    "cyclic": "generators",
    "dihedral": "generators",
    "symmetric": "generators",
    "GrayCode": "graycode",
    "DirectProduct": "group_constructs",
    "AbelianGroup": "named_groups",
    "AlternatingGroup": "named_groups",
    "CyclicGroup": "named_groups",
    "DihedralGroup": "named_groups",
    "RubikGroup": "named_groups",
    "SymmetricGroup": "named_groups",
    "IntegerPartition": "partitions",
    "Partition": "partitions",
    "RGS_enum": "partitions",
    "RGS_rank": "partitions",
    "RGS_unrank": "partitions",
    "Collector": "pc_groups",
    "PolycyclicGroup": "pc_groups",
    "Coset": "perm_groups",
    "PermutationGroup": "perm_groups",
    "SymmetricPermutationGroup": "perm_groups",
    "Cycle": "permutations",
    "Permutation": "permutations",
    "Polyhedron": "polyhedron",
    "cube": "polyhedron",
    "dodecahedron": "polyhedron",
    "icosahedron": "polyhedron",
    "octahedron": "polyhedron",
    "tetrahedron": "polyhedron",
    "Prufer": "prufer",
    "Subset": "subsets",
}
_MODULES = frozenset(_EXPORTS.values())

__all__ = [
    "AbelianGroup",
    "AlternatingGroup",
    "Collector",
    "Coset",
    "Cycle",
    "CyclicGroup",
    "DihedralGroup",
    "DirectProduct",
    "GrayCode",
    "IntegerPartition",
    "Partition",
    "Permutation",
    "PermutationGroup",
    "PolycyclicGroup",
    "Polyhedron",
    "Prufer",
    "RGS_enum",
    "RGS_rank",
    "RGS_unrank",
    "RubikGroup",
    "Subset",
    "SymmetricGroup",
    "SymmetricPermutationGroup",
    "alternating",
    "cube",
    "cyclic",
    "dihedral",
    "dodecahedron",
    "free_group",
    "icosahedron",
    "octahedron",
    "symmetric",
    "tetrahedron",
]


def __getattr__(name):
    if name in _EXPORTS:
        module = _import_module("." + _EXPORTS[name], __name__)
        value = getattr(module, name)
    elif name in _MODULES:
        value = _import_module("." + name, __name__)
    else:
        raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
    globals()[name] = value
    return value


def __dir__():
    return sorted(set(globals()) | set(_EXPORTS) | _MODULES)
