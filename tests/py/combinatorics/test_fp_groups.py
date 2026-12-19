"""Free groups, rewriting systems, coset enumeration, finitely presented
groups and homomorphisms against SymPy on handpicked presentations."""

import random

import pytest
import sympy
import sympy.combinatorics.coset_table
import sympy.combinatorics.fp_groups
import sympy.combinatorics.free_groups
import sympy.combinatorics.homomorphisms
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.combinatorics.coset_table as _bela_sympy_combinatorics_coset_table  # noqa: F401 - load the submodule
import sympy_bela.sympy.combinatorics.fp_groups as _bela_sympy_combinatorics_fp_groups  # noqa: F401 - load the submodule
import sympy_bela.sympy.combinatorics.free_groups as _bela_sympy_combinatorics_free_groups  # noqa: F401 - load the submodule
import sympy_bela.sympy.combinatorics.homomorphisms as _bela_sympy_combinatorics_homomorphisms  # noqa: F401 - load the submodule
from sympy.combinatorics.fp_groups import FpGroup as SourceFpGroup
from sympy.combinatorics.free_groups import free_group as source_free_group
from sympy_bela.sympy.combinatorics.fp_groups import FpGroup
from sympy_bela.sympy.combinatorics.free_groups import free_group

PRESENTATIONS = [
    "[x**3, y**5, (x*y)**2]",
    "[x**2, y**3, (x*y)**4]",
    "[x**4, y**2, x*y*x**-1*y]",
    "[x*y*x**-1*y**-1, y**5, x**4]",
    "[x**3, y**3, x**-1*y**-1*x*y]",
    "[x**2, y**8, x*y*x**-1*y]",
    "[x**2*y**2, y**-1*x*y*x**-3]",
    "[x**3*y**-3, (x*y)**3, (x*y**-1)**2]",
    "[x**2, x**5, y**3]",
]

WORDS = [
    "x**5*y*x**2*y**-4*x",
    "x**2*z**-2*x",
    "(x*y)**-3*z",
    "x*x**-1",
    "y*x*y**-1*x**-3",
    "z**4*y**-2",
]

CASES = (
    [f"F.generators[0]**3 < {w}" for w in WORDS]
    + [f"({w}).letter_form" for w in WORDS]
    + [f"({w}).cyclic_reduction(removed=True)" for w in WORDS]
    + [f"({w}).identity_cyclic_reduction()" for w in WORDS]
    + [f"sorted(({w}).cyclic_conjugates())" for w in WORDS]
    + [f"({w}).eliminate_word(x, y**2*z, _all=True)" for w in WORDS]
    + [f"({w}).eliminate_words({{x**2: y, z: x**-1}})" for w in WORDS]
    + [f"({w}).subword(1, 4)" for w in WORDS]
    + [f"({w}).cyclic_subword(2, 9)" for w in WORDS]
    + [f"({w}).power_of(x)" for w in WORDS]
    + [f"str({w})" for w in WORDS]
)

FP_CASES = []
for rels in PRESENTATIONS:
    FP_CASES += [
        f"FpGroup(G2, {rels}).order()",
        f"simplify_presentation(FpGroup(G2, {rels})).relators",
        f"reidemeister_presentation(FpGroup(G2, {rels}), [x])",
        f"coset_enumeration_r(FpGroup(G2, {rels}), [y]).table",
        f"_std(coset_enumeration_c(FpGroup(G2, {rels}), [x*y]))",
        f"[L.table for L in low_index_subgroups(FpGroup(G2, {rels}), 4)]",
        f"FpGroup(G2, {rels})._rewriting_system.rules",
        f"FpGroup(G2, {rels}).reduce(x*y*x*y*x**-3*y**2)",
    ]


def _std(C):
    C.compress()
    C.standardize()
    return C.table


def env(M):
    ns = {}
    for mod in (
        M.combinatorics.free_groups,
        M.combinatorics.fp_groups,
        M.combinatorics.coset_table,
        M.combinatorics.homomorphisms,
    ):
        ns.update({k: v for k, v in vars(mod).items() if not k.startswith("__")})
    F, x, y, z = ns["free_group"]("x, y, z")
    G2 = ns["free_group"]("x, y")[0]
    ns.update(F=F, x=x, y=y, z=z, G2=G2, _std=_std)
    return ns


def run(M, src, ns_hook=None):
    ns = env(M)
    if src.startswith("FpGroup") or "G2" in src:
        ns.update(x=ns["G2"].generators[0], y=ns["G2"].generators[1])
    try:
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"
    return str(r)


@pytest.mark.parametrize("src", CASES + FP_CASES)
def test_same_as_sympy(src):
    # Retain the adopted cyclic-subword correction. Cyclic conjugates now
    # follow the active exact-1.14 coverage contract, including the identity.
    adopted = {
        "(x*x**-1).cyclic_subword(2, 9)": (
            "ERR ZeroDivisionError: division by zero",
            "<identity>",
        ),
    }
    if src in adopted:
        old, master = adopted[src]
        assert run(sympy, src) == old
        assert run(sympy_bela, src) == master
    else:
        assert run(sympy_bela, src) == run(sympy, src)


def test_homomorphisms():
    def go(M):
        ns = env(M)
        G2 = ns["G2"]
        a, b = G2.generators
        G = ns["FpGroup"](G2, [a**3, b**3, (a * b) ** 2])
        H = ns["FpGroup"](G2, [b**3, a**3, (b * a) ** 2])
        check, T = ns["group_isomorphism"](G, H)
        out = [check, T(a * b**2 * a**-1)]
        K, T = G.subgroup([a * b], homomorphism=True)
        out += [K.relators, T(K.generators), T.is_injective()]
        out.append(ns["is_isomorphic"](G, ns["FpGroup"](G2, [a**2, b**3])))
        return str(out)

    assert go(sympy_bela) == go(sympy)


def groups():
    f, x = free_group("x")
    sf, sx = source_free_group("x")
    return FpGroup(f, [x**2]), x, SourceFpGroup(sf, [sx**2]), sx


def test_presentation_and_rewriting():
    g, x, expected, sx = groups()
    assert int(g.order()) == int(expected.order())
    actual_rules, source_rules = g._rewriting_system, expected._rewriting_system
    assert str(actual_rules.reduce(x**3)) == str(source_rules.reduce(sx**3))
    actual_rules.set_max(100)
    source_rules.set_max(100)
    assert actual_rules.maxeqns == source_rules.maxeqns


def test_standard_random_seed():
    g, _, expected, _ = groups()
    state = random.getstate()
    try:
        random.seed(714)
        value = str(expected.random())
        random.seed(714)
        assert str(g.random()) == value
    finally:
        random.setstate(state)


def test_word_public_operations():
    _, x, y = free_group("x y")
    _, sx, sy = source_free_group("x y")
    for actual, expected in [
        (x * y * x**-1, sx * sy * sx**-1),
        ((x * y) ** -3, (sx * sy) ** -3),
        (
            (x * y * x**-1).identity_cyclic_reduction(),
            (sx * sy * sx**-1).identity_cyclic_reduction(),
        ),
        ((x * y).subword(0, 1), (sx * sy).subword(0, 1)),
    ]:
        assert str(actual) == str(expected)
