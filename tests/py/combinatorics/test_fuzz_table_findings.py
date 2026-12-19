"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md): bela gives
SymPy's result or raises its exception, through the catalog runner."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from _native_cases_data.discrete.combinatorics.core.cases import _G, _PERM, _p

from just.capi.gen_capi_native_tests import call

_S3 = _G("SymmetricGroup(3)")

CASES = [
    # DirectProduct's slice assignment: CyclicGroup(0) has degree 0 and the
    # generator [0], which grows the list (was a panic).
    ("AbelianGroup", [4, 0], {}),
    ("AbelianGroup", [0, 3], {}),
    ("AbelianGroup", [0], {}),
    # A point past the degree is SymPy's IndexError (were panics).
    ("PermutationGroup.stabilizer", [_S3, 5], {}),
    ("PermutationGroup.schreier_vector", [_S3, 3], {}),
    ("PermutationGroup.orbit_rep", [_S3, 0, 5], {}),
    ("PermutationGroup.orbit_rep", [_S3, 5, 0], {}),
    ("PermutationGroup.orbit_rep", [_S3, 0, 2, [-1, 0, 7]], {}),
    ("PermutationGroup.orbit_rep", [_S3, 0, 2, [-1, 0, -2]], {}),
    ("PermutationGroup.orbit_rep", [_S3, 0, 2, [-1, 0]], {}),
    ("PermutationGroup.coset_factor", [_S3, [1, 0, 5]], {}),
    ("PermutationGroup.coset_factor", [_S3, [0, 5, 1]], {}),
    ("PermutationGroup.coset_factor", [_S3, [1, 0, 5], True], {}),
    # Python's list indexing: a negative point counts from the end
    # (orbit_transversal lists it as given), past the degree is an
    # IndexError (were OverflowError and panics).
    ("PermutationGroup.orbit_transversal", [_G("DihedralGroup(4)"), -1], {}),
    (
        "PermutationGroup.orbit_transversal",
        [_G("DihedralGroup(4)"), -1],
        {"pairs": True},
    ),
    (
        "PermutationGroup.orbit_transversal",
        [_G("DihedralGroup(4)"), 5],
        {"pairs": True},
    ),
    ("PermutationGroup.orbit_transversal", [_G("DihedralGroup(4)"), -5], {}),
    ("PermutationGroup.orbit_transversal", [_G("DihedralGroup(0)"), 0], {}),
    ("PermutationGroup.orbit_rep", [_G("DihedralGroup(4)"), -1, 2], {}),
    ("PermutationGroup.orbit_rep", [_G("DihedralGroup(4)"), 0, -4], {}),
    ("PermutationGroup.orbit_rep", [_G("DihedralGroup(4)"), 0, -3], {}),
    ("PermutationGroup.orbit_rep", [_G("DihedralGroup(4)"), 0, -9], {}),
    ("PermutationGroup.pointwise_stabilizer", [_G("SymmetricGroup(5)"), [0, 5]], {}),
    # DihedralGroup(0): degree 0, generator Permutation(0) (was a panic).
    ("PermutationGroup.generate_dimino", [_G("DihedralGroup(0)")], {}),
    # A rank past size! - 1 reads negative indices (was a panic); a
    # negative size is an empty list. (Ranks whose array has repeated
    # entries, such as (3, 7), give SymPy an invalid Permutation; bela
    # raises the constructor's ValueError.)
    *(
        ("Permutation.unrank_trotterjohnson", [_PERM, n, r], {})
        for n, r in [(3, 10), (4, 100), (5, 10**30), (-1, 0), (-3, 4)]
    ),
    ("Permutation.unrank_nonlex", [_PERM, -1, -1], {}),
    ("Permutation.unrank_nonlex", [_PERM, -2, 5], {}),
    # list(range(1, n)) + [0] for a negative order.
    ("CyclicGroup", [-1], {}),
    ("DihedralGroup", [-1], {}),
    ("RGS_generalized", [-1], {}),
    ("RGS_generalized", [-2], {}),
    # Base points and free indices past the slots (were panics).
    (
        "canonical_free",
        [
            [0, 10],
            [_p(1, 0, 2, 3, 5, 4), _p(2, 3, 0, 1, 4, 5)],
            _p(2, 1, 0, 3, 4, 5),
            4,
        ],
        {},
    ),
    ("canonical_free", [[0], [_p(1, 0, 2, 3, 5, 4)], _p(2, 1, 0, 3, 4, 5), 9], {}),
    ("tensor_gens", [[0], [_p(1, 0, 2, 3)], [[0], [10]], 1], {}),
]


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding(op, args, kwargs):
    assert call(sympy_bela, op, args, kwargs) == call(sympy, op, args, kwargs)
    # The fuzzer's rendering tells Python ints from SymPy Integers.
    from just.fuzzing._fuzz_table_run import _render

    def typed(lib):
        return call(lib, op, args, kwargs, render=lambda v: _render(v, lib))

    assert typed(sympy_bela) == typed(sympy)


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding_through_c(op, args, kwargs):
    from just.native import native_parity

    outcomes = native_parity.case_outcomes(op, args, kwargs)
    if outcomes is not None:
        py, c = outcomes
        assert py == c


def _p11_outcome(lib, src):
    from importlib import import_module

    comb = import_module(f"{lib.__name__}.combinatorics")
    tc = import_module(f"{lib.__name__}.combinatorics.tensor_can")
    names = {
        n: getattr(comb, n)
        for n in [
            "Permutation",
            "PermutationGroup",
            "SymmetricGroup",
            "AlternatingGroup",
            "DihedralGroup",
            "CyclicGroup",
        ]
    }
    names |= {
        n: getattr(tc, n)
        for n in ("get_transversals", "dummy_sgs", "double_coset_can_rep")
    }
    try:
        r = eval(src, names)
    except Exception as e:  # noqa: BLE001 - the exception type is the contract
        return type(e).__name__, str(e)
    return "ok", repr(r)


@pytest.mark.parametrize(
    "src",
    [
        # Python indexing past the degree is an IndexError (were panics).
        "DihedralGroup(0).orbit([0, 1])",
        "SymmetricGroup(3).orbit(5)",
        "SymmetricGroup(3).orbit([0, 4], 'union')",
        "SymmetricGroup(3).orbit([0, 1])",
        "sorted(SymmetricGroup(3).orbit([0, 1], 'sets'), key=sorted)",
        "PermutationGroup([Permutation(3)]).orbit([0, 7])",
        "AlternatingGroup(4).schreier_sims_incremental(base=[2, 10])",
        "AlternatingGroup(4).schreier_sims_incremental(base=[2, 3])",
        "list(CyclicGroup(0).generate(method='dimino'))",
        "list(CyclicGroup(3).generate(method='dimino'))",
        # AlternatingGroup: any n below 3 other than 1 and 2 fails on
        # `a[0], a[1], a[2] = ...`.
        "AlternatingGroup(0)",
        "AlternatingGroup(-1)",
        "SymmetricGroup(3).commutator(0, AlternatingGroup(0))",
        # tensor_can: Python list indexing and Permutation-only sgens.
        "get_transversals([0, 2], [Permutation(0)])",
        "get_transversals([0, 1], [Permutation(0, 1, 2)])",
        "dummy_sgs([10, 3, 4, 5], None, 6)",
        "dummy_sgs([0, 1, 2, 3], 0, 4)",
        "dummy_sgs([5, 6], 1, 6)",
        (
            "double_coset_can_rep([[0, 1, 2, 3, 3, 5]], [0], [0, 2],"
            " [[2, 1, 0, 3, 4, 5, 7, 6], [4, 1, 2, 3, 0, 5, 7, 6]],"
            " [{0: [0, 1, 2, 3, 4, 5, 6, 7]}, {2: [0, 1, 2, 3, 4, 5, 6, 7]}], Permutation(0))"
        ),
        "double_coset_can_rep([[0, 1]], [0], [], [], [], Permutation(0))",
    ],
)
def test_pass11_permutation_indexing(src):
    assert _p11_outcome(sympy_bela, src) == _p11_outcome(sympy, src)
