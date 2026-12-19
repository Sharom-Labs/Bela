"""Finitely presented groups (``sympy.combinatorics.fp_groups``).

``FpGroup`` holds a free group and relators; the coset enumerations,
orders, subgroup presentations, simplifications and low index subgroups
are computed in Rust (``bela_combinatorics::fp_groups``)."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.combinatorics.coset_table import (
    CosetTable,
    coset_enumeration_c,
    coset_enumeration_r,
)
from sympy_bela.combinatorics.free_groups import FreeGroup, FreeGroupElement, free_group
from sympy_bela.combinatorics.rewritingsystem import RewritingSystem
from sympy_bela.core import S, symbols  # noqa: F401 -- live source binding
from sympy_bela.printing.defaults import DefaultPrinting
from sympy_bela.utilities.magic import pollute  # noqa: F401 -- live source binding

_fp_order = _r._native_function("fp_order", sys.modules[__name__])
_fp_is_infinite = _r._native_function("fp_is_infinite", sys.modules[__name__])
_fp_finite_index_subgroup = _r._native_function(
    "fp_finite_index_subgroup", sys.modules[__name__]
)
_fp_most_frequent_generator = _r._native_function(
    "fp_most_frequent_generator", sys.modules[__name__]
)
_fp_random = _r._native_function("fp_random", sys.modules[__name__])
_fp_perm_images = _r._native_function("fp_perm_images", sys.modules[__name__])
_fp_contains = _r._native_function("fp_contains", sys.modules[__name__])
_fp_low_index = _r._native_function("fp_low_index", sys.modules[__name__])
_fp_simplify = _r._native_function("fp_simplify", sys.modules[__name__])
_fp_reidemeister = _r._native_function("fp_reidemeister", sys.modules[__name__])
_fp_perm_presentation = _r._native_function(
    "fp_perm_presentation", sys.modules[__name__]
)
_fp_strong_presentation = _r._native_function(
    "fp_strong_presentation", sys.modules[__name__]
)

__all__ = [
    "fp_group",
    "vfp_group",
    "xfp_group",
]


fp_group = _r._native_function("fp_group", sys.modules[__name__])
xfp_group = _r._native_function("xfp_group", sys.modules[__name__])


vfp_group = _r._native_function("vfp_group", sys.modules[__name__])


def _words(group, ws):
    return [group._word(w) for w in ws]


class FpGroup(DefaultPrinting):
    """The finitely presented group ``fr_grp / <relators>``."""

    is_group = True
    is_FpGroup = True
    is_PermutationGroup = False

    def __init__(self, fr_grp, relators):
        self.free_group = fr_grp
        self.relators = relators
        self.generators = self._generators()
        self.dtype = type(
            "FpGroupElement",
            (FpGroupElement,),
            {"group": self, "__module__": type(self).__module__},
        )
        self._coset_table = None
        self._is_standardized = False
        self._order = None
        self._center = None
        self._rewriting_system = RewritingSystem(self)
        self._perm_isomorphism = None

    def _generators(self):
        return self.free_group.generators

    def _rels(self):
        return _words(self.free_group, self.relators)

    def _names(self):
        return [str(g) for g in self.generators]

    def make_confluent(self):
        self._rewriting_system.make_confluent()

    def reduce(self, word):
        return self._rewriting_system.reduce(word)

    def equals(self, word1, word2):
        if self.reduce(word1 * word2**-1) == self.identity:
            return True
        if self._rewriting_system.is_confluent:
            return False
        return None

    @property
    def identity(self):
        return self.free_group.identity

    def __contains__(self, g):
        return g in self.free_group

    def subgroup(self, gens, C=None, homomorphism=False):
        if not all(isinstance(g, FreeGroupElement) for g in gens):
            raise ValueError("Generators must be `FreeGroupElement`s")
        if not all(g.group == self.free_group for g in gens):
            raise ValueError("Given generators are not members of the group")
        if homomorphism:
            g, rels, _gens = reidemeister_presentation(
                self, gens, C=C, homomorphism=True
            )
        else:
            g, rels = reidemeister_presentation(self, gens, C=C)
        if g:
            g = FpGroup(g[0].group, rels)
        else:
            g = FpGroup(free_group("")[0], [])
        if homomorphism:
            from sympy_bela.combinatorics.homomorphisms import homomorphism

            return g, homomorphism(g, self, g.generators, _gens, check=False)
        return g

    def coset_enumeration(
        self, H, strategy="relator_based", max_cosets=None, draft=None, incomplete=False
    ):
        if not max_cosets:
            max_cosets = CosetTable.coset_table_max_limit
        enumerate_ = (
            coset_enumeration_r if strategy == "relator_based" else coset_enumeration_c
        )
        C = enumerate_(
            self, H, max_cosets=max_cosets, draft=draft, incomplete=incomplete
        )
        if C.is_complete():
            C.compress()
        return C

    def standardize_coset_table(self):
        self._coset_table.standardize()
        self._is_standardized = True

    def coset_table(
        self, H, strategy="relator_based", max_cosets=None, draft=None, incomplete=False
    ):
        if not H:
            if self._coset_table is not None:
                if not self._is_standardized:
                    self.standardize_coset_table()
            else:
                C = self.coset_enumeration(
                    [],
                    strategy,
                    max_cosets=max_cosets,
                    draft=draft,
                    incomplete=incomplete,
                )
                self._coset_table = C
                self.standardize_coset_table()
            return self._coset_table.table
        C = self.coset_enumeration(
            H, strategy, max_cosets=max_cosets, draft=draft, incomplete=incomplete
        )
        C.standardize()
        return C.table

    def order(self, strategy="relator_based"):
        if self._order is not None:
            return self._order
        if self._coset_table is not None:
            self._order = len(self._coset_table.table)
        else:
            o = _fp_order(len(self.generators), self._rels(), self._names())
            self._order = S.Infinity if o is None else o
        return self._order

    def _is_infinite(self):
        return True if _fp_is_infinite(len(self.generators), self._rels()) else None

    def _finite_index_subgroup(self, s=None):
        r = _fp_finite_index_subgroup(len(self.generators), self._rels())
        if r is None:
            return None, None
        half, st = r
        C = CosetTable(self, [self.free_group._elem(w) for w in half])
        C._st = st
        return C.subgroup, C

    def most_frequent_generator(self):
        w = _fp_most_frequent_generator(len(self.generators), self._rels())
        return self.free_group._elem(w)

    def random(self):
        return self.free_group._elem(_fp_random(len(self.generators)))

    def index(self, H, strategy="relator_based"):
        if H == []:
            return self.order()
        return len(self.coset_enumeration(H, strategy).table)

    def __str__(self):
        if self.free_group.rank > 30:
            return f"<fp group with {self.free_group.rank} generators>"
        return f"<fp group on the generators {self.generators}>"

    __repr__ = __str__

    def _to_perm_group(self):
        from sympy_bela.combinatorics.homomorphisms import homomorphism
        from sympy_bela.combinatorics.perm_groups import PermutationGroup
        from sympy_bela.combinatorics.permutations import Permutation

        if self.order() is S.Infinity:
            raise NotImplementedError(
                "Permutation presentation of infinite groups is not implemented"
            )
        if self._perm_isomorphism:
            T = self._perm_isomorphism
            P = T.image()
        else:
            self.coset_table([])
            images = [Permutation(i) for i in _fp_perm_images(self._coset_table._st)]
            P = PermutationGroup(images)
            T = homomorphism(self, P, self.generators, images, check=False)
            self._perm_isomorphism = T
        return P, T

    def _perm_group_list(self, method_name, *args):
        from sympy_bela.combinatorics.perm_groups import PermutationGroup

        P, T = self._to_perm_group()
        perm_result = getattr(P, method_name)(*args)
        single = isinstance(perm_result, PermutationGroup)
        if single:
            perm_result = [perm_result]
        result = [T.invert(group.generators) for group in perm_result]
        return result[0] if single else result

    def derived_series(self):
        return self._perm_group_list("derived_series")

    def lower_central_series(self):
        return self._perm_group_list("lower_central_series")

    def center(self):
        return self._perm_group_list("center")

    def derived_subgroup(self):
        return self._perm_group_list("derived_subgroup")

    def centralizer(self, other):
        T = self._to_perm_group()[1]
        return self._perm_group_list("centralizer", T(other))

    def normal_closure(self, other):
        T = self._to_perm_group()[1]
        return self._perm_group_list("normal_closure", T(other))

    def _perm_property(self, attr):
        return getattr(self._to_perm_group()[0], attr)

    @property
    def is_abelian(self):
        return self._perm_property("is_abelian")

    @property
    def is_nilpotent(self):
        return self._perm_property("is_nilpotent")

    @property
    def is_solvable(self):
        return self._perm_property("is_solvable")

    @property
    def elements(self):
        P, T = self._to_perm_group()
        return T.invert(P.elements)

    @property
    def is_cyclic(self):
        if len(self.generators) <= 1:
            return True
        try:
            P, _T = self._to_perm_group()
        except NotImplementedError:
            raise NotImplementedError(
                "Check for infinite Cyclic group is not implemented"
            ) from None
        return P.is_cyclic

    def abelian_invariants(self):
        try:
            P, _T = self._to_perm_group()
        except NotImplementedError:
            raise NotImplementedError(
                "abelian invariants is not implementedfor infinite group"
            ) from None
        return P.abelian_invariants()

    def composition_series(self):
        try:
            P, _T = self._to_perm_group()
        except NotImplementedError:
            raise NotImplementedError(
                "composition series is not implementedfor infinite group"
            ) from None
        return P.composition_series()


class FpSubgroup(DefaultPrinting):
    """The subgroup of a finitely presented (or free) group generated by
    ``gens`` (its normal closure with ``normal``)."""

    def __init__(self, G, gens, normal=False):
        super().__init__()
        self.parent = G
        self.generators = list({g for g in gens if g != G.identity})
        self._min_words = None
        self.C = None
        self.normal = normal

    def __contains__(self, g):
        if isinstance(self.parent, FreeGroup):
            raise NotImplementedError(
                "membership in subgroups of free groups is not implemented"
            )
        if self.C is None:
            self.C = self.parent.coset_enumeration(self.generators)
        return _fp_contains(self.C._st, self.parent.free_group._word(g))

    def order(self):
        if not self.generators:
            return S.One
        if isinstance(self.parent, FreeGroup):
            return S.Infinity
        if self.C is None:
            self.C = self.parent.coset_enumeration(self.generators)
        return self.parent.order() / len(self.C.table)

    def to_FpGroup(self):
        if isinstance(self.parent, FreeGroup):
            gen_syms = [f"x_{i}" for i in range(len(self.generators))]
            return free_group(", ".join(gen_syms))[0]
        return self.parent.subgroup(self.generators, C=self.C)

    def __str__(self):
        if len(self.generators) > 30:
            return f"<fp subgroup with {len(self.generators)} generators>"
        return f"<fp subgroup on the generators {self.generators}>"

    __repr__ = __str__


def low_index_subgroups(G, N, Y=()):
    """The coset tables of the subgroups of ``G`` of index at most ``N``
    containing the words ``Y``."""
    F = G.free_group
    states = _fp_low_index(
        len(G.generators),
        _words(F, G.relators),
        N,
        _words(F, Y),
        CosetTable.coset_table_max_limit,
    )
    out = []
    for st in states:
        C = CosetTable(G, [])
        C._st = st
        out.append(C)
    return out


def simplify_presentation(*args, change_gens=False):
    """Simplify a presentation: an ``FpGroup``, or ``(gens, rels)``."""
    if len(args) == 1:
        if not isinstance(args[0], FpGroup):
            raise TypeError("The argument must be an instance of FpGroup")
        G = args[0]
        gens, rels = simplify_presentation(
            G.generators, G.relators, change_gens=change_gens
        )
        if gens:
            return FpGroup(gens[0].group, rels)
        return FpGroup(FreeGroup([]), [])
    if len(args) != 2:
        raise RuntimeError("Not enough arguments" if not args else "Too many arguments")
    gens, rels = args[0][:], args[1][:]
    if not gens:
        return gens, rels
    group = gens[0].group
    g, r, renumbered = _fp_simplify(
        _words(group, gens), _words(group, rels), change_gens
    )
    if change_gens:
        F = free_group([group.symbols[w[0][0]] for w in g])[0]
        return F.generators, [F._elem(w) for w in renumbered]
    return [group._elem(w) for w in g], [group._elem(w) for w in r]


def reidemeister_presentation(fp_grp, H, C=None, homomorphism=False):
    """A presentation ``(generators, relators)`` of the subgroup generated
    by ``H`` (with ``homomorphism``, also the elements of ``fp_grp`` the
    generators stand for)."""
    if not C:
        C = coset_enumeration_r(fp_grp, H)
    names, rels, elems = _fp_reidemeister(C._st, [str(g) for g in fp_grp.generators])
    if names:
        F = free_group(", ".join(names))[0]
        gens, rels = F.generators, tuple(F._elem(w) for w in rels)
    else:
        gens, rels = (), ()
    C.schreier_generators = tuple(gens)
    C.reidemeister_relators = tuple(rels)
    if homomorphism:
        return gens, rels, [fp_grp.free_group._elem(w) for w in elems]
    return gens, rels


def _perm_presentation(G):
    """``G.presentation()`` of a permutation group ``G``: an ``FpGroup`` (a
    free group of rank 0 for a trivial group on one generator)."""
    r = _fp_perm_presentation(G)
    if r is None:
        return free_group([])[0]
    names, rels = r
    if not names:
        return FpGroup(FreeGroup([]), [])
    F = free_group(", ".join(names))[0]
    return FpGroup(F, [F._elem(w) for w in rels])


def _perm_strong_presentation(G):
    """``G.strong_presentation()``: a presentation of the permutation group
    ``G`` on its strong generators, simplified."""
    names, rels = _fp_strong_presentation(G)
    F = free_group(", ".join(names))[0]
    return simplify_presentation(FpGroup(F, [F._elem(w) for w in rels]))


FpGroupElement = FreeGroupElement
