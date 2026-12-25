"""sympy.combinatorics.perm_groups, named_groups, util, polyhedron and
tensor_can against SymPy (randomized methods with a fixed seed)."""

import copy
import pickle

import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.combinatorics as _bela_sympy_combinatorics  # noqa: F401 - load the submodule
import sympy_bela.sympy.combinatorics.named_groups as _bela_sympy_combinatorics_named_groups  # noqa: F401 - load the submodule
import sympy_bela.sympy.combinatorics.perm_groups as _bela_sympy_combinatorics_perm_groups  # noqa: F401 - load the submodule
import sympy_bela.sympy.combinatorics.polyhedron as _bela_sympy_combinatorics_polyhedron  # noqa: F401 - load the submodule
import sympy_bela.sympy.combinatorics.tensor_can as _bela_sympy_combinatorics_tensor_can  # noqa: F401 - load the submodule
import sympy_bela.sympy.combinatorics.util as _bela_sympy_combinatorics_util  # noqa: F401 - load the submodule
import pytest
import sympy
import sympy.combinatorics
import sympy.combinatorics.named_groups
import sympy.combinatorics.perm_groups
import sympy.combinatorics.polyhedron
import sympy.combinatorics.tensor_can
import sympy.combinatorics.util
import sympy.core.random
from sympy_bela import _random
from sympy_bela.sympy.combinatorics import Permutation, PermutationGroup
from sympy_bela.sympy.combinatorics.perm_groups import _orbit, _orbits
from sympy_bela.sympy.combinatorics.tensor_can import _is_minimal_bsgs, riemann_bsgs
from sympy.combinatorics import Permutation as SP
from sympy.combinatorics import Permutation as SourcePermutation
from sympy.combinatorics import PermutationGroup as SG
from sympy.combinatorics import PermutationGroup as SourceGroup
from sympy.combinatorics.perm_groups import _orbit as source_orbit
from sympy.combinatorics.tensor_can import _is_minimal_bsgs as source_minimal
from sympy.combinatorics.tensor_can import riemann_bsgs as source_riemann

GROUPS = [
    "SymmetricGroup(5)",
    "AlternatingGroup(6)",
    "DihedralGroup(8)",
    "CyclicGroup(6)",
    "AbelianGroup(2, 3, 4)",
    "SymmetricGroup(3)*CyclicGroup(4)",
    "PermutationGroup(Permutation(1, 5)(2, 4), Permutation(0, 1, 2, 3, 4, 5))",
    "PermutationGroup([Permutation(0, 1, 3), Permutation(3)(0, 1)])",
    "PermutationGroup(Permutation(1, 3, size=8)(0, 2, 4, 6), Permutation(5, 7, size=8)(0, 2, 4, 6))",
    "RubikGroup(2)",
    "tetrahedron.pgroup",
]
QUERIES = [
    "G",
    "G.order()",
    "G.base",
    "G.strong_gens",
    "G.basic_orbits",
    "G.basic_transversals",
    "G.basic_stabilizers",
    "G.is_abelian",
    "G.is_cyclic",
    "G.is_dihedral",
    "G.is_solvable",
    "G.is_nilpotent",
    "G.is_perfect",
    "G.is_transitive()",
    "G.is_transitive(strict=False)",
    "G.transitivity_degree",
    "G.is_primitive()",
    "G.is_symmetric",
    "G.is_alternating",
    "G.is_alt_sym()",
    "G.max_div",
    "G.orbits()",
    "G.orbit(0)",
    "G.orbit([0, 1])",
    "G.orbit([0, 1], action='sets')",
    "G.orbit_transversal(0, True)",
    "G.schreier_vector(1)",
    "G.orbit_rep(0, 2)",
    "G.stabilizer(0)",
    "G.pointwise_stabilizer([0, 1])",
    "G.center()",
    "G.derived_subgroup()",
    "G.derived_series()",
    "G.lower_central_series()",
    "G.abelian_invariants()",
    "G.minimal_block([0, 2])",
    "G.minimal_blocks()",
    "G.random_pr()",
    "G.random()",
    "G.random_stab(0)",
    "G.schreier_sims_incremental()",
    "G.schreier_sims_incremental(base=[2, 1])",
    "G.schreier_sims_random()",
    "list(G.generate())[:12]",
    "list(G.generate_dimino())[:12]",
    "G.coset_factor(G.generators[-1]**3)",
    "G.coset_rank(G.generators[0])",
    "G.coset_unrank(5)",
    "G.generator_product(G.generators[0]*G.generators[-1])",
    "G.generator_product(G.generators[0]*G.generators[-1], original=True)",
    "G.make_perm(5, seed=[1, 0, 1, 1, 0])",
    "G.sylow_subgroup(2)",
    "G.sylow_subgroup(3)",
    "G.centralizer(G.generators[0])",
    "G.normal_closure(G.generators[0])",
    "G.conjugacy_classes()[:3]",
    "G.composition_series()",
    "G.contains(G.generators[0]**2)",
    "_remove_gens(*G.schreier_sims_incremental())",
    "G.baseswap(G.base, G.strong_gens, 0)",
]

#: Queries too slow (in SymPy) for the larger groups.
HEAVY = {
    "G.center()",
    "G.derived_series()",
    "G.lower_central_series()",
    "G.abelian_invariants()",
    "G.sylow_subgroup(2)",
    "G.sylow_subgroup(3)",
    "G.centralizer(G.generators[0])",
    "G.conjugacy_classes()[:3]",
    "G.composition_series()",
    "G.is_perfect",
    "G.is_nilpotent",
    "G.is_dihedral",
    "list(G.generate())[:12]",
    "list(G.generate_dimino())[:12]",
}
LARGE = {"RubikGroup(2)", "AlternatingGroup(6)"}

CASES = [(g, q) for g in GROUPS for q in QUERIES if not (g in LARGE and q in HEAVY)] + [
    (
        "None",
        "AlternatingGroup(5).coset_transversal(PermutationGroup(Permutation(0, 1, 2), Permutation(1, 2)(3, 4)))",
    ),
    (
        "None",
        "SymmetricGroup(4).coset_table(PermutationGroup(Permutation(0, 1, 2, 3), Permutation(0, 1)))",
    ),
    ("None", "SymmetricGroup(10).sylow_subgroup(2)"),
    ("None", "SymmetricGroup(30).sylow_subgroup(3).abelian_invariants()"),
    ("None", "DihedralGroup(6).is_normal(SymmetricGroup(6))"),
    ("None", "AlternatingGroup(4).is_subgroup(SymmetricGroup(4))"),
    (
        "None",
        "[(p, p.faces, p.edges, p.pgroup) for p in (cube, octahedron, icosahedron)]",
    ),
    (
        "None",
        "canonicalize(Permutation([2, 1, 0, 3, 4, 5]), [0, 1, 2, 3], 0, (get_symmetric_group_sgs(2)[0], get_symmetric_group_sgs(2)[1], 1, 0), (get_symmetric_group_sgs(1)[0], get_symmetric_group_sgs(1)[1], 2, 0))",
    ),
    (
        "None",
        "canonicalize(Permutation([0, 2, 4, 6, 1, 3, 5, 7, 8, 9]), list(range(8)), 0, (riemann_bsgs[0], riemann_bsgs[1], 2, 0))",
    ),
]


def run(M, group, src, rand):
    ns = {}
    for mod in ("named_groups", "perm_groups", "polyhedron", "tensor_can", "util"):
        ns.update(vars(getattr(M.combinatorics, mod)))
    ns.update(vars(M.combinatorics))
    rand.seed(17)
    try:
        ns["G"] = eval(group, ns)
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(r, M.Basic):
        return M.srepr(r)
    return M.sstr(r)


@pytest.mark.parametrize(("group", "src"), CASES)
def test_same_as_sympy(group, src):
    if (group, src) == ("CyclicGroup(6)", "G.schreier_sims_random()"):
        # SymPy needs two base points; this group has one.
        assert run(sympy, group, src, sympy.core.random).startswith("ERR IndexError")
        G = sympy_bela.combinatorics.named_groups.CyclicGroup(6)
        base, gens = G.schreier_sims_random()
        assert base == [0]
        assert sympy_bela.combinatorics.PermutationGroup(gens).order() == 6
        return
    assert run(sympy_bela, group, src, _random) == run(
        sympy, group, src, sympy.core.random
    )


def test_group_properties_and_cache_views():
    g = PermutationGroup(Permutation(0, 1, 2), Permutation(0, 1, size=3))
    source = SG(SP(0, 1, 2), SP(0, 1, size=3))
    for name in (
        "degree",
        "base",
        "basic_orbits",
        "is_abelian",
        "is_trivial",
        "is_solvable",
        "is_nilpotent",
        "is_perfect",
        "is_cyclic",
        "is_dihedral",
    ):
        assert getattr(g, name) == getattr(source, name)


def test_global_orbit_helpers():
    gens, source = [Permutation(0, 1, 2)], [SP(0, 1, 2)]
    assert _orbit(3, gens, 0) == source_orbit(3, source, 0)
    assert _orbit(3, gens, [0, 1], "tuples") == source_orbit(
        3, source, [0, 1], "tuples"
    )
    assert _orbits(3, gens) == [{0, 1, 2}]


@pytest.mark.parametrize("protocol", range(6))
def test_group_pickle_and_copies(protocol):
    g = PermutationGroup(Permutation(0, 1, 2))
    expected = SourceGroup(SourcePermutation(0, 1, 2))
    copies = [copy.copy(g), copy.deepcopy(g)]
    if protocol < 2:
        # Basic rejects these protocols in both implementations.
        for value in (g, expected):
            with pytest.raises(NotImplementedError, match="protocol 2 or higher"):
                pickle.dumps(value, protocol)
    else:
        copies.append(pickle.loads(pickle.dumps(g, protocol)))
    # SymPy's own copied group can lack _generators; use the intact source
    # as the oracle rather than making that unrelated bug a prerequisite.
    for actual in copies:
        assert [p.array_form for p in actual.generators] == [
            p.array_form for p in expected.generators
        ]
        assert actual.order() == expected.order()


def test_invalid_degree_matches_source():
    for group, permutation in (
        (PermutationGroup, Permutation),
        (SourceGroup, SourcePermutation),
    ):
        with pytest.raises(ValueError, match="max element should not exceed 1"):
            group(permutation(0, 1), permutation(0, 1, 2), degree=2)


def test_riemann_and_minimal_bsgs():
    expected_base, expected_gens = source_riemann
    base, gens = riemann_bsgs
    assert base == expected_base
    assert [p.array_form for p in gens] == [p.array_form for p in expected_gens]
    assert _is_minimal_bsgs(base, gens) == source_minimal(expected_base, expected_gens)
