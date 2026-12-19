"""Continuous fuzz seed 209, cases 30 and 268: mixed permutation degrees."""

import pytest
import sympy_bela.sympy.combinatorics as subject

# SymPy's IndexErrors below are crashes, reproduced for now (follow-up in
# T0390).
ERRORS = {
    "normal_closure of an identity of another degree": (
        lambda cb: cb.DihedralGroup(3).normal_closure(cb.Permutation(3))
    ),
    "normal_closure of a permutation of another degree": (
        lambda cb: cb.DihedralGroup(3).normal_closure(cb.Permutation([2, 3, 0, 1]))
    ),
    "commutator outside the smaller action": (
        lambda cb: cb.AbelianGroup(2, 3).commutator(
            cb.AbelianGroup(2, 3), cb.AlternatingGroup(3)
        )
    ),
}


def _error(cb, case):
    try:
        ERRORS[case](cb)
    except Exception as e:  # noqa: BLE001 - compare exception class and message
        return [type(e).__name__, str(e)]
    return None


@pytest.mark.parametrize("case", ERRORS)
def test_mixed_degree_operations_raise_the_reference_error(
    case, stored_sympy_reference
):
    def reference():
        import sympy.combinatorics as cb

        return _error(cb, case)

    expected = stored_sympy_reference(
        "[exception class, message] of a combinatorics operation",
        {"case": case},
        reference,
    )
    assert _error(subject, case) == expected


def test_group_operations_preserve_the_common_action():
    cb = subject
    group = cb.SymmetricGroup(3)
    cycle = cb.Permutation(0, 1, 2, size=3)
    extended_cycle = cb.Permutation(0, 1, 2, size=4)
    for subgroup in (
        group.normal_closure(cycle),
        group.commutator(group, group),
        group.commutator(group, cb.PermutationGroup(extended_cycle)),
    ):
        assert subgroup.degree == 3
        assert subgroup.order() == 3
        assert subgroup.contains(cycle)
