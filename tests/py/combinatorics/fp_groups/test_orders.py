"""Orders of finitely presented groups, infinite ones included."""

import signal

import pytest
from sympy_bela.sympy import oo
from sympy_bela.sympy.combinatorics import Permutation, PermutationGroup
from sympy_bela.sympy.combinatorics.fp_groups import FpGroup
from sympy_bela.sympy.combinatorics.free_groups import free_group

F, x, y = free_group("x, y")


def test_presentation_of_a_group_of_order_120():
    group = PermutationGroup(
        [Permutation([0, 4, 1, 3, 2]), Permutation([2, 4, 3, 0, 1])]
    )
    assert group.order() == 120
    assert group.presentation().order() == 120
    relators = [x**3, y**6, (y * x**-1) ** 4, (y * x * y**-1 * x**-1) ** 2]
    assert FpGroup(F, [*relators, (y * x) ** 4]).order() == 120


@pytest.mark.parametrize(
    "relators, order",
    [
        ([x**2, y**2, (x * y) ** 5], 10),
        ([x**2, y**3, (x * y) ** 3], 12),
        ([x**2, y**3, (x * y) ** 4], 24),
        ([x**2, y**3, (x * y) ** 5], 60),
        ([x**4, x**2 * y**-2, y**-1 * x * y * x], 8),
        ([x, y], 1),
        ([x**2 * y**-1 * x**-1, y], 1),
        ([x * y * x**-1 * y**-2, y * x * y**-1 * x**-2], 1),
    ],
)
def test_finite_orders(relators, order):
    assert FpGroup(F, relators).order() == order


@pytest.mark.parametrize(
    "relators",
    [
        *([], [x], [x**2 * y**-3], [x**2, y**2], [x**2, y**3], [F.identity]),
        *([x * y * x**-1 * y**-1], [x**2, y**3, (x * y) ** 6]),
    ],
)
def test_infinite_orders(relators):
    assert FpGroup(F, relators).order() is oo


def test_one_generator():
    G, z = free_group("z")
    assert FpGroup(G, [z**0]).order() is oo
    assert FpGroup(G, []).order() is oo
    assert FpGroup(G, [z**6, z**4]).order() == 2


def test_enumeration_can_be_interrupted():
    class Stopped(Exception):
        pass

    def stop(*_):
        raise Stopped

    # The triangle group (2, 3, 7) is infinite and perfect.
    group = FpGroup(F, [x**2, y**3, (x * y) ** 7])
    old = signal.signal(signal.SIGALRM, stop)
    signal.setitimer(signal.ITIMER_REAL, 0.05)
    try:
        with pytest.raises(Stopped):
            for _ in range(1000):
                group.coset_enumeration([], max_cosets=10**7)
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, old)


def test_isomorphism_with_generators_that_are_equal():
    from sympy_bela.sympy.combinatorics.homomorphisms import (
        group_isomorphism,
        is_isomorphic,
    )
    from sympy_bela.sympy.combinatorics.named_groups import CyclicGroup

    group = FpGroup(F, [x * y**-1, x**4])
    assert is_isomorphic(group, CyclicGroup(4))
    assert not is_isomorphic(group, CyclicGroup(2))
    found, t = group_isomorphism(group, CyclicGroup(4))
    assert found and t.is_isomorphism()
    assert t(x) == t(y) and t(x).order() == 4
