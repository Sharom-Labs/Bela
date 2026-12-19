"""Seeded generator products, including the original sequence protocol."""

from _native_case_types import ST, E

G = ST("combinatorics.SymmetricGroup", 3)
CASES = [
    ("PermutationGroup.make_perm", [G, None], {}),
    ("PermutationGroup.make_perm", [G, 7], {"seed": 17}),
    ("PermutationGroup.make_perm", [G, 0], {"seed": -5}),
    ("PermutationGroup.make_perm", [G, -1], {"seed": 3}),
    ("PermutationGroup.make_perm", [G, [0, 1, 0]], {}),
    ("PermutationGroup.make_perm", [G, 2], {"seed": [-1, 10, 0, 1]}),
    ("PermutationGroup.make_perm", [G, "3"], {"seed": 1}),
    ("PermutationGroup.make_perm", [G, 2.9], {"seed": 9}),
    ("PermutationGroup.make_perm", [G, E("Tuple(0, 1)")], {}),
    ("PermutationGroup.make_perm", [G, 1], {"seed": [0.0]}),
    ("PermutationGroup.make_perm", [G, 2], {"seed": [0]}),
]
