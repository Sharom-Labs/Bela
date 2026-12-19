"""Group homomorphisms against SymPy: the predicates (signatures, results on
real cyclic homomorphisms, bad receivers), views, composition and errors."""

import importlib
import inspect

import pytest
from sympy.combinatorics import Permutation as SP
from sympy.combinatorics import PermutationGroup as SG
from sympy.combinatorics.homomorphisms import GroupHomomorphism as SH
from sympy.combinatorics.homomorphisms import group_isomorphism as source_isomorphism
from sympy.combinatorics.homomorphisms import homomorphism as source_homomorphism
from sympy_bela.sympy.combinatorics import Permutation, PermutationGroup
from sympy_bela.sympy.combinatorics.homomorphisms import (
    GroupHomomorphism,
    group_isomorphism,
    homomorphism,
)

PREDICATES = ["is_injective", "is_surjective", "is_isomorphism", "is_trivial"]


def owner(root):
    return importlib.import_module(root + ".combinatorics.homomorphisms")


@pytest.mark.parametrize("name", PREDICATES)
def test_predicate_signatures(name):
    actual, reference = (
        getattr(owner(root).GroupHomomorphism, name) for root in ("sympy_bela", "sympy")
    )
    assert inspect.signature(actual) == inspect.signature(reference)
    assert not inspect.isfunction(actual)


@pytest.mark.parametrize("name", PREDICATES)
@pytest.mark.parametrize("image", [0, 1, 2])
def test_predicates_on_cyclic_homomorphism(name, image):
    def run(root):
        groups = importlib.import_module(root + ".combinatorics.named_groups")
        group = groups.CyclicGroup(3)
        generator = group.generators[0]
        hom = owner(root).homomorphism(group, group, [generator], [generator**image])
        return getattr(hom, name)()

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("name", ["is_injective", "is_isomorphism", "is_trivial"])
@pytest.mark.parametrize("receiver", [None, 1, []])
def test_predicate_bad_receiver(name, receiver):
    def run(root):
        try:
            getattr(owner(root).GroupHomomorphism, name)(receiver)
        except AttributeError as error:
            return type(error).__name__, str(error)
        pytest.fail("invalid receiver accepted")

    assert run("sympy_bela") == run("sympy")


def test_homomorphism_views_and_apply():
    for p, group, hom in (
        (Permutation, PermutationGroup, GroupHomomorphism),
        (SP, SG, SH),
    ):
        gen = p(0, 1, 2)
        g = group(gen)
        h = hom(g, g, {gen: gen})
        assert h.domain is g
        assert h.codomain is g
        assert h(gen) == gen
        assert h(gen**2) == gen**2
        assert h.compose(h)(gen) == gen


def test_construct_and_isomorphism_controls():
    p, sp = Permutation(0, 1, 2), SP(0, 1, 2)
    g, sg = PermutationGroup(p), SG(sp)
    h = homomorphism(g, g, [p], [p], check=False)
    source = source_homomorphism(sg, sg, [sp], [sp], check=False)
    assert h(p**2).array_form == source(sp**2).array_form
    assert group_isomorphism(g, g, isomorphism=False) == source_isomorphism(
        sg, sg, isomorphism=False
    )


def test_callback_exception_identity():
    class Failure(Exception):
        pass

    failure = Failure("group callback")

    class Group(PermutationGroup):
        @property
        def identity(self):
            raise failure

    gen = Permutation(0, 1, 2)
    g = Group(gen)
    h = GroupHomomorphism(g, g, {gen: gen})
    with pytest.raises(Failure) as caught:
        h(gen**2)
    assert caught.value is failure
