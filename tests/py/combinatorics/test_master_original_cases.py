"""Complete original required-gap functions from pinned SymPy master.

Source: 33ba4758383a77c8a49a97f01ba08d7184fb59db, combinatorics/tests/.
Only the imports are retargeted; assertions and function bodies are unchanged.
PRs: #29055 (the drift TSV's #1 is spurious), #29033, #28570, #28662,
#28638, #28639, #29492, #28651, #29366, #28661.
See docs/notes/combinatorics-master-adoptions.md for old/new outcomes.
"""

# Preserve upstream comparisons and unused presentation names verbatim.
from sympy.testing.pytest import raises
from sympy_bela.sympy import Symbol
from sympy_bela.sympy.combinatorics.fp_groups import FpGroup
from sympy_bela.sympy.combinatorics.free_groups import free_group
from sympy_bela.sympy.combinatorics.homomorphisms import is_isomorphic
from sympy_bela.sympy.combinatorics.named_groups import (
    AbelianGroup,
    AlternatingGroup,
    SymmetricGroup,
)
from sympy_bela.sympy.combinatorics.permutations import Cycle, Permutation

F, x, y, z = free_group("x, y, z")
a = Symbol("a")


# assert w3.eliminate_word(x, y*x) == y*x*y*x**2*y*x*y*x*y*x*z**3
# assert w3.eliminate_word(x, x*y) == x*y*x**2*y*x*y*x*y*x*y*z**3


def test_FreeGroupElm_cyclic():
    F, x, y = free_group("x y")
    w = x * y * x**-1
    rot = w.cyclic_subword(1, 1 + len(w))
    assert rot == y
    identity = F.identity
    assert identity.cyclic_subword(3, 7) == identity
    # D23's exact-1.14 contract requires no cyclic conjugates of the identity.
    assert identity.cyclic_conjugates() == set()
    assert x.is_cyclic_conjugate(identity) is False
    assert identity.is_cyclic_conjugate(x * x**-1)
    v = x * y * x * y * x
    assert v.cyclic_conjugates() == {
        x * y * x**2 * y,
        x**2 * y * x * y,
        y * x * y * x**2,
        y * x**2 * y * x,
        x * y * x * y * x,
    }


def test_fpgroup_isomorphism():

    # S3
    F, r, s = free_group("r, s")
    G = FpGroup(F, [r**3, s**2, s * r * s * r])
    F, a, b = free_group("a, b")
    H = FpGroup(F, [a**2, b**2, (a * b) ** 3])
    assert is_isomorphic(G, H)

    # D4
    n = 4
    F, r, s = free_group("r, s")
    G = FpGroup(F, [r**n, s**2, s * r * s * r])
    F, a, b = free_group("a, b")
    H = FpGroup(F, [a**2, b**2, (a * b) ** n])
    assert is_isomorphic(G, H)

    # Q8
    F, i, j = free_group("i, j")
    G = FpGroup(F, [i**4, i**2 * j**-2, j**-1 * i * j * i])
    F, x, y = free_group("x, y")
    H = FpGroup(F, [x**4, x**2 * y**-2, y**-1 * x * y * x])
    assert is_isomorphic(G, H)

    # S4
    F, a, b = free_group("a, b")
    G = FpGroup(F, [a**4, b**2, (a * b) ** 3])
    F, s, t, u = free_group("s, t, u")
    H = FpGroup(F, [s**2, t**2, u**2, (s * t) ** 3, (t * u) ** 3, (s * u) ** 2])
    assert is_isomorphic(G, H)

    # C2^3 vs C4xC2
    F, a, b, c = free_group("a, b, c")
    G = FpGroup(
        F,
        [
            a**2,
            b**2,
            c**2,
            a * b * a**-1 * b**-1,
            a * c * a**-1 * c**-1,
            b * c * b**-1 * c**-1,
        ],
    )
    F, x, y = free_group("x, y")
    H = FpGroup(F, [x**4, y**4, x**2 * y**-2, x * y * (y * x) ** -1])
    assert not is_isomorphic(G, H)

    # Q8 vs D4
    F, i, j = free_group("i, j")
    G = FpGroup(F, [i**4, i**2 * j**-2, j**-1 * i * j * i])
    F, r, s = free_group("r, s")
    H = FpGroup(F, [r**4, s**2, (r * s) ** 2])
    assert not is_isomorphic(G, H)

    # A4
    F, s, t = free_group("s, t")
    G = FpGroup(F, [s**2, t**3, (s * t) ** 3])
    F, x, y = free_group("x, y")
    H = FpGroup(F, [x**2, y**3, (x * y) ** 3])
    assert is_isomorphic(G, H)


def test_AlternatingGroup():
    G = AlternatingGroup(5)
    elements = list(G.generate())
    assert len(elements) == 60
    assert [perm.is_even for perm in elements] == [True] * 60
    H = AlternatingGroup(1)
    assert H.order() == 1
    L = AlternatingGroup(2)
    assert L.order() == 1
    assert L.degree == 2
    assert SymmetricGroup(2).index(L) == 2


def test_AbelianGroup():
    A = AbelianGroup(3, 3, 3)
    assert A.order() == 27
    assert A.is_abelian is True

    B = AbelianGroup(1)
    assert B.order() == 1
    assert B.degree == 1
    r = B.random()
    assert r == B.identity


def test_Cycle():
    assert str(Cycle()) == "()"
    assert Cycle(Cycle(1, 2)) == Cycle(1, 2)
    assert Cycle(1, 2).copy() == Cycle(1, 2)
    assert list(Cycle(1, 3, 2)) == [0, 3, 1, 2]
    assert Cycle(1, 2)(2, 3) == Cycle(1, 3, 2)
    assert Cycle(1, 2)(2, 3)(4, 5) == Cycle(1, 3, 2)(4, 5)
    assert Permutation(Cycle(1, 2)(2, 1, 0, 3)).cyclic_form, Cycle(0, 2, 1)
    raises(ValueError, lambda: Cycle().list())
    assert Cycle(1, 2).list() == [0, 2, 1]
    assert Cycle(1, 2).list(4) == [0, 2, 1, 3]
    assert Cycle(3).list(2) == [0, 1]
    assert Cycle(3).list(6) == [0, 1, 2, 3, 4, 5]
    assert Permutation(Cycle(1, 2), size=4) == Permutation([0, 2, 1, 3])
    assert str(Cycle(1, 2)(4, 5)) == "(1 2)(4 5)"
    assert str(Cycle(1, 2)) == "(1 2)"
    assert Cycle(Permutation(list(range(3)))) == Cycle()
    assert Cycle(1, 2).list() == [0, 2, 1]
    assert Cycle(1, 2).list(4) == [0, 2, 1, 3]
    assert Cycle().size == 0
    # Issue #28658: Cycle().list(size=0) should return [] not [0]
    assert Cycle().list(size=0) == []
    assert Cycle().list(size=0) == Permutation([]).list(size=0)

    raises(ValueError, lambda: Cycle((1, 2)))
    raises(ValueError, lambda: Cycle(1, 2, 1))
    raises(TypeError, lambda: Cycle(1, 2) * {})
    raises(ValueError, lambda: Cycle(4)[a])
    raises(ValueError, lambda: Cycle(2, -4, 3))

    # check round-trip
    p = Permutation([[1, 2], [4, 3]], size=5)
    assert Permutation(Cycle(p)) == p
