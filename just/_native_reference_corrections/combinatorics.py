"""Reviewed native reference corrections: combinatorics. Pure-moved from the shared ledger."""

from _native_case_types import T

CORRECTIONS = {}

CORRECTIONS.update(
    {
        ("AlternatingGroup", "[2]", "{}"): (
            "PermutationGroup([\n    (0)])",
            "PermutationGroup([\n    (1)])",
            "docs/known-differences.md#adopted-master-corrections-finite-groups-free-words-and-container-ownership",
        ),
    }
)

CORRECTIONS.update(
    {
        (
            "PermutationGroup.is_normal",
            "[\"(lambda Permutation, PermutationGroup, SymmetricGroup, AlternatingGroup, DihedralGroup, CyclicGroup, AbelianGroup, RubikGroup, Coset, SymmetricPermutationGroup: CyclicGroup(3))(*(getattr(__import__(__name__.split('.')[0] + '.combinatorics').combinatorics, n) for n in ('Permutation', 'PermutationGroup', 'SymmetricGroup', 'AlternatingGroup', 'DihedralGroup', 'CyclicGroup', 'AbelianGroup', 'RubikGroup', 'Coset', 'SymmetricPermutationGroup')))\", \"(lambda Permutation, PermutationGroup, SymmetricGroup, AlternatingGroup, DihedralGroup, CyclicGroup, AbelianGroup, RubikGroup, Coset, SymmetricPermutationGroup: SymmetricGroup(4))(*(getattr(__import__(__name__.split('.')[0] + '.combinatorics').combinatorics, n) for n in ('Permutation', 'PermutationGroup', 'SymmetricGroup', 'AlternatingGroup', 'DihedralGroup', 'CyclicGroup', 'AbelianGroup', 'RubikGroup', 'Coset', 'SymmetricPermutationGroup')))\"]",
            "{'strict': False}",
        ): (
            "True",
            "False",
            "docs/known-differences.md#adopted-master-corrections-finite-groups-free-words-and-container-ownership",
        ),
    }
)

CORRECTIONS.update(
    {
        (
            "PermutationGroup.random",
            "[\"(lambda Permutation, PermutationGroup, SymmetricGroup, AlternatingGroup, DihedralGroup, CyclicGroup, AbelianGroup, RubikGroup, Coset, SymmetricPermutationGroup: PermutationGroup(Permutation(3)))(*(getattr(__import__(__name__.split('.')[0] + '.combinatorics').combinatorics, n) for n in ('Permutation', 'PermutationGroup', 'SymmetricGroup', 'AlternatingGroup', 'DihedralGroup', 'CyclicGroup', 'AbelianGroup', 'RubikGroup', 'Coset', 'SymmetricPermutationGroup')))\"]",
            "{}",
        ): (
            ("ValueError", "String must not be empty"),
            "(3)",
            "docs/known-differences.md#adopted-master-corrections-finite-groups-free-words-and-container-ownership",
        ),
    }
)

CORRECTIONS.update(
    {
        (
            "PermutationGroup.random",
            "[\"(lambda Permutation, PermutationGroup, SymmetricGroup, AlternatingGroup, DihedralGroup, CyclicGroup, AbelianGroup, RubikGroup, Coset, SymmetricPermutationGroup: PermutationGroup(Permutation(3)))(*(getattr(__import__(__name__.split('.')[0] + '.combinatorics').combinatorics, n) for n in ('Permutation', 'PermutationGroup', 'SymmetricGroup', 'AlternatingGroup', 'DihedralGroup', 'CyclicGroup', 'AbelianGroup', 'RubikGroup', 'Coset', 'SymmetricPermutationGroup')))\"]",
            "{'af': True}",
        ): (
            ("ValueError", "String must not be empty"),
            "[0, 1, 2, 3]",
            "docs/known-differences.md#adopted-master-corrections-finite-groups-free-words-and-container-ownership",
        ),
    }
)

# The already-adopted public permutation-length policy (#29119). The private
# 1.14 kernels remain unchanged; see test_counting_length_master.py.
CORRECTIONS[("nP", repr([3, -1]), "{}")] = (
    "1",
    ("ValueError", "k cannot be negative"),
    "docs/known-differences.md#adopted-master-corrections-permutation-lengths-and-exprbuilder-dispatch",
)

# Preserve the existing engine's empty-multiset coefficients: there are no
# k-element subsets for k > 0. SymPy 1.14's _AOP_product(()) pops an empty list.
for _length in (2, 3, 4):
    CORRECTIONS[("nC", repr([T(""), _length]), "{}")] = (
        ("IndexError", "pop from empty list"),
        "0",
        "docs/known-differences.md#empty-multiset-combination-coefficients",
    )
