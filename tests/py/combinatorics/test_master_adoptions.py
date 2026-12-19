"""Literal 1.14/master outcomes and independent mathematical checks.

The complete original functions live in test_master_original_cases.py.
No reference cache entry is changed to mask an adopted correction.
"""

import importlib
import itertools
import random

import pytest


def namespace(package):
    ns = {}
    for module in (
        "free_groups",
        "fp_groups",
        "homomorphisms",
        "named_groups",
        "partitions",
        "perm_groups",
        "permutations",
        "subsets",
    ):
        ns.update(vars(importlib.import_module(f"{package}.combinatorics.{module}")))
    return ns


# (PR, exact operation/setup, literal SymPy 1.14 value, literal master value).
CASES = [
    (
        "29055",
        "F,x,y = free_group('x,y')",
        "(x*y).eliminate_word(F.identity,x)",
        "RecursionError",
        "ValueError: gen must be a non-empty word",
    ),
    (
        "29033",
        "F,x,y = free_group('x,y'); w=x*y*x**-1",
        "w.cyclic_subword(1,1+len(w))",
        "y*x**-1*x",
        "y",
    ),
    (
        "29055",
        "F,x = free_group('x')",
        "F.identity.cyclic_subword(3,7)",
        "ZeroDivisionError: division by zero",
        "<identity>",
    ),
    (
        "29055",
        "F,x = free_group('x')",
        "F.identity.cyclic_conjugates()",
        "set()",
        "set()",  # D23: active exact-1.14 contract supersedes this adoption.
    ),
    (
        "28570",
        "a=Permutation(0,1)(2,4)(3,5); b=Permutation(0,2)(1,3)(4,5); H=PermutationGroup([a,b])",
        "is_isomorphic(SymmetricGroup(3),H)",
        "False",
        "True",
    ),
    (
        "28662",
        "F,r,s=free_group('r,s'); G=FpGroup(F,[r**3,s**2,s*r*s*r]); F,a,b=free_group('a,b'); H=FpGroup(F,[a**2,b**2,(a*b)**3])",
        "is_isomorphic(G,H)",
        "False",
        "True",
    ),
    ("28638", "G=AlternatingGroup(2)", "G.degree", "1", "2"),
    ("28638", "G=AlternatingGroup(2)", "SymmetricGroup(2).index(G)", "None", "2"),
    ("28638", "G=AlternatingGroup(2)", "G.is_transitive()", "True", "False"),
    (
        "28639",
        "G=AbelianGroup(1)",
        "G.random()",
        "ValueError: String must not be empty",
        "(0)",
    ),
    (
        "29492",
        "p=Partition([1,2],[3,4]); blocks=p.partition; blocks[0].append(99)",
        "p.partition",
        "[[1, 2, 99], [3, 4]]",
        "[[1, 2], [3, 4]]",
    ),
    (
        "29492",
        "p=IntegerPartition([1,1,2,3]); d=p.as_dict(); d[99]=1",
        "p.as_dict()",
        "{3: 1, 2: 1, 1: 2, 99: 1}",
        "{3: 1, 2: 1, 1: 2}",
    ),
    (
        "28651",
        "H=SymmetricGroup(3).sylow_subgroup(2); c=H.polycyclic_group().collector",
        "len(c.induced_pcgs(H.generators[:]))",
        "0",
        "1",
    ),
    (
        "28651",
        "H=SymmetricGroup(3).sylow_subgroup(2); c=H.polycyclic_group().collector",
        "c.constructive_membership_test(c.induced_pcgs(H.generators[:]),H.identity)",
        "False",
        "[0]",
    ),
    (
        "28651",
        "G=SymmetricGroup(8).sylow_subgroup(3); c=G.polycyclic_group().collector",
        "[g.order() for g in c.induced_pcgs([G[0],G[1]])]",
        "[3]",
        "[3, 3]",
    ),
    (
        "29366",
        "G=SymmetricGroup(3); H=PermutationGroup(Permutation([1,0,2])); cached=H.is_abelian",
        "H.is_normal(G)",
        "True",
        "False",
    ),
    ("28661", "", "Cycle().list(size=0)", "[0]", "[]"),
    (
        "29492",
        "a=Subset(['c'],['a','b','c']); subset=a.subset; superset=a.superset; subset.append('a'); superset.append('d')",
        "(a.subset,a.superset)",
        "(['c', 'a'], ['a', 'b', 'c', 'd'])",
        "(['c'], ['a', 'b', 'c'])",
    ),
]


def outcome(package, setup, expression):
    ns = namespace(package)
    exec(setup, ns)  # noqa: S102 - fixed test programs, never external input
    try:
        return str(eval(expression, ns))
    except RecursionError:
        return "RecursionError"
    except Exception as exc:  # noqa: BLE001 - literal exception is the regression
        return f"{type(exc).__name__}: {exc}"


@pytest.mark.parametrize("pr,setup,expression,old,master", CASES)
def test_literal_adoptions(pr, setup, expression, old, master):
    assert outcome("sympy", setup, expression) == old, f"1.14 baseline for #{pr}"
    assert outcome("sympy_bela", setup, expression) == master, f"adopted #{pr}"


def test_original_induced_pcgs_doctest():
    # All original examples, including the earlier Sylow-2 example (#28651).
    from sympy_bela.sympy.combinatorics.named_groups import SymmetricGroup

    S = SymmetricGroup(8)
    G = S.sylow_subgroup(2)
    collector = G.polycyclic_group().collector
    ipcgs = collector.induced_pcgs([G[0], G[1]])
    assert [gen.order() for gen in ipcgs] == [2, 2, 2]
    G = S.sylow_subgroup(3)
    collector = G.polycyclic_group().collector
    ipcgs = collector.induced_pcgs([G[0], G[1]])
    assert [gen.order() for gen in ipcgs] == [3, 3]


def test_trivial_group_unranking_and_sampling_preserve_degree():
    from sympy_bela.sympy.combinatorics.perm_groups import PermutationGroup
    from sympy_bela.sympy.combinatorics.permutations import Permutation

    for degree in range(1, 6):
        G = PermutationGroup(Permutation(degree - 1))
        assert G.order() == 1
        assert G.coset_unrank(0) == G.identity
        assert G.coset_unrank(0, af=True) == list(range(degree))
        assert G.random() == G.identity
        assert G.random(af=True) == list(range(degree))
        assert G.coset_unrank(-1) is None
        assert G.coset_unrank(1) is None


def test_seeded_word_rotation_inverse_and_substitution_laws():
    from sympy_bela.sympy.combinatorics.free_groups import free_group

    F, x, y, z = free_group("x,y,z")
    rng = random.Random(29033)
    alphabet = [x, y, z, x**-1, y**-1, z**-1]
    for _ in range(80):
        w = F.identity
        for _ in range(rng.randrange(16)):
            w *= rng.choice(alphabet)
        assert w * w**-1 == F.identity
        assert (w**-1) ** -1 == w
        for start in range(len(w)):
            expected = w.subword(start, len(w)) * w.subword(0, start)
            assert w.cyclic_subword(start, start + len(w)) == expected
        # Elimination by the identity defines the homomorphism x -> 1.
        transformed = w.eliminate_word(x, _all=True)
        assert transformed.exponent_sum(y) == w.exponent_sum(y)
        assert transformed.exponent_sum(z) == w.exponent_sum(z)
        assert transformed.generator_count(x) == 0
        with pytest.raises(ValueError, match="gen must be a non-empty word"):
            w.eliminate_word(F.identity)


def test_fp_preimage_relations_membership_and_inverse_laws():
    # #28662: preimages must be words in image generators, modulo relators.
    from sympy_bela.sympy.combinatorics.fp_groups import FpGroup
    from sympy_bela.sympy.combinatorics.free_groups import free_group
    from sympy_bela.sympy.combinatorics.homomorphisms import homomorphism
    from sympy_bela.sympy.combinatorics.named_groups import SymmetricGroup
    from sympy_bela.sympy.combinatorics.permutations import Permutation

    F, a, b = free_group("a,b")
    H = FpGroup(F, [a**2, b**2, (a * b) ** 3])
    E, t = free_group("t")
    T = homomorphism(E, H, [t], [a * b])
    for exponent in range(-5, 6):
        g = (a * b) ** exponent
        assert H.equals(T(T.invert(g)), g)
    for g in [a, b, a * b * a]:
        with pytest.raises(
            ValueError, match="Given element is not in the image of the homomorphism."
        ):
            T.invert(g)
    P = SymmetricGroup(3)
    T = homomorphism(E, P, [t], [Permutation(0, 1, 2)])
    for g in T.image().generate():
        assert T(T.invert(g)) == g
    with pytest.raises(
        ValueError, match="Given element is not in the image of the homomorphism."
    ):
        T.invert(Permutation(2)(0, 1))


def test_seeded_s3_relabelings_preserve_isomorphism_and_group_laws():
    from sympy_bela.sympy.combinatorics.homomorphisms import group_isomorphism, is_isomorphic
    from sympy_bela.sympy.combinatorics.named_groups import CyclicGroup, SymmetricGroup
    from sympy_bela.sympy.combinatorics.perm_groups import PermutationGroup
    from sympy_bela.sympy.combinatorics.permutations import Permutation

    rng = random.Random(28570)
    a = Permutation(0, 1)(2, 4)(3, 5)
    b = Permutation(0, 2)(1, 3)(4, 5)
    G = SymmetricGroup(3)
    for _ in range(12):
        points = list(range(6))
        rng.shuffle(points)
        p = Permutation(points)
        H = PermutationGroup([p**-1 * a * p, p**-1 * b * p])
        assert H.order() == 6
        found, T = group_isomorphism(G, H)
        assert found
        elements = list(G.generate())
        assert len({T(g) for g in elements}) == 6
        for g in elements:
            assert T(g**-1) == T(g) ** -1
            for h in elements:
                assert T(g * h) == T(g) * T(h)
        assert not is_isomorphic(CyclicGroup(6), H)


def test_pcgs_final_depth_reconstructs_every_small_subgroup_element():
    from sympy_bela.sympy.combinatorics.named_groups import SymmetricGroup

    for n, prime in [(3, 2), (4, 2), (8, 3)]:
        H = SymmetricGroup(n).sylow_subgroup(prime)
        c = H.polycyclic_group().collector
        ipcgs = c.induced_pcgs(H.generators[:])
        # Verify every element, not just existence of the first generator.
        for g in H.generate():
            coordinates = c.constructive_membership_test(ipcgs, g)
            assert coordinates is not False
            reconstructed = H.identity
            for base, exponent in zip(ipcgs, coordinates, strict=True):
                reconstructed *= base**exponent
            assert reconstructed == g


def test_final_depth_pcgs_proper_subgroup_rejects_nonmembers():
    from sympy_bela.sympy.combinatorics.named_groups import SymmetricGroup

    G = SymmetricGroup(3)
    pc = G.polycyclic_group()
    c = pc.collector
    last = pc.pcgs[-1]
    ipcgs = c.induced_pcgs([last])
    assert ipcgs == [last]
    assert c.constructive_membership_test(ipcgs, G.identity) == [0]
    for element in G.generate():
        coordinates = c.constructive_membership_test(ipcgs, element)
        if element in G.subgroup([last]):
            assert coordinates is not False
            assert last ** coordinates[0] == element
        else:
            assert coordinates is False


def test_seeded_aliases_do_not_change_partition_or_subset_identity():
    from sympy_bela.sympy.combinatorics.partitions import IntegerPartition, Partition
    from sympy_bela.sympy.combinatorics.subsets import Subset

    rng = random.Random(29492)
    for n in range(2, 10):
        p = Partition(list(range(n)), [n])
        expected = p.partition
        original_hash, rank, rgs = hash(p), p.rank, p.RGS
        for _ in range(10):
            blocks = p.partition
            rng.choice(blocks).append(99)
            blocks.append([100])
            assert p.partition == expected
            assert (hash(p), p.rank, p.RGS) == (original_hash, rank, rgs)
        integer = IntegerPartition([n, 1, 1])
        counts = integer.as_dict()
        counts[99] = 17
        assert integer.as_dict() == {n: 1, 1: 2}
        for items in itertools.combinations(range(n), 1):
            subset = Subset(list(items), list(range(n)))
            before = subset.rank_binary, subset.rank_gray, subset.rank_lexicographic
            subset.subset.append(99)
            subset.superset.clear()
            assert subset.subset == list(items)
            assert subset.superset == list(range(n))
            assert before == (
                subset.rank_binary,
                subset.rank_gray,
                subset.rank_lexicographic,
            )
