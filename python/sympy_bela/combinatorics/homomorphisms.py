"""Group homomorphisms (``sympy.combinatorics.homomorphisms``) between
permutation groups, finitely presented groups and free groups; the
algorithms are in Rust (``bela_combinatorics::homomorphisms``)."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core.singleton import S as S  # noqa: PLC0414 - live source singleton registry

_hom_new = _r._native_function("hom_new", sys.modules[__name__])
_hom_op = _r._native_function("hom", sys.modules[__name__])
_hom_construct = _r._native_function("hom_homomorphism", sys.modules[__name__])
_hom_check = _r._native_function("hom_check", sys.modules[__name__])
_hom_isomorphism = _r._native_function("hom_isomorphism", sys.modules[__name__])

__all__ = [
    "GroupHomomorphism",
    "group_isomorphism",
    "homomorphism",
    "is_isomorphic",
]


def _wrap(st):
    h = GroupHomomorphism.__new__(GroupHomomorphism)
    h._st = st
    return h


class GroupHomomorphism:
    """A homomorphism given by the images of the domain's generators."""

    def __init__(self, domain, codomain, images):
        self._st = _hom_new(domain, codomain, list(images.items()))

    def _h(self, op, *args):
        return _hom_op(self._st, op, *args)

    @property
    def domain(self):
        return self._h("domain")

    @property
    def codomain(self):
        return self._h("codomain")

    @property
    def images(self):
        return dict(self._h("images"))

    @property
    def _kernel(self):
        return self._h("_kernel")

    @_kernel.setter
    def _kernel(self, value):
        self._h("set_kernel", value)

    @property
    def _image(self):
        return self._h("_image")

    @_image.setter
    def _image(self, value):
        self._h("set_image", value)

    def invert(self, g):
        from sympy_bela.combinatorics.free_groups import FreeGroupElement
        from sympy_bela.combinatorics.permutations import Permutation

        if isinstance(g, (Permutation, FreeGroupElement)):
            return self._h("invert", g)
        if isinstance(g, list):
            return [self.invert(e) for e in g]
        return None

    def kernel(self):
        return self._h("kernel")

    def image(self):
        return self._h("image")

    def _apply(self, elem):
        if elem not in self.domain:
            if isinstance(elem, (list, tuple)):
                return [self._apply(e) for e in elem]
            raise ValueError("The supplied element does not belong to the domain")
        return self._h("apply", elem)

    def __call__(self, elem):
        return self._apply(elem)

    def compose(self, other):
        return _wrap(self._h("compose", other._st))

    def restrict_to(self, H):
        return _wrap(self._h("restrict_to", H))

    def invert_subgroup(self, H):
        return self._h("invert_subgroup", H)


_r._native_install(GroupHomomorphism, "GroupHomomorphism")


def homomorphism(domain, codomain, gens, images=(), check=True):
    """The homomorphism from ``domain`` to ``codomain`` taking ``gens`` to
    ``images`` (the other generators to the identity)."""
    from sympy_bela.combinatorics.fp_groups import FpGroup
    from sympy_bela.combinatorics.free_groups import FreeGroup
    from sympy_bela.combinatorics.perm_groups import PermutationGroup

    if not isinstance(domain, (PermutationGroup, FpGroup, FreeGroup)):
        raise TypeError("The domain must be a group")
    if not isinstance(codomain, (PermutationGroup, FpGroup, FreeGroup)):
        raise TypeError("The codomain must be a group")
    return _wrap(_hom_construct(domain, codomain, list(gens), list(images), check))


def _check_homomorphism(domain, codomain, images):
    return _hom_check(domain, codomain, list(images.items()))


def group_isomorphism(G, H, isomorphism=True):
    """Whether ``G`` and ``H`` are isomorphic, and (``isomorphism``) an
    isomorphism or None."""
    from sympy_bela.combinatorics.fp_groups import FpGroup
    from sympy_bela.combinatorics.perm_groups import PermutationGroup

    if not isinstance(G, (PermutationGroup, FpGroup)):
        raise TypeError("The group must be a PermutationGroup or an FpGroup")
    if not isinstance(H, (PermutationGroup, FpGroup)):
        raise TypeError("The group must be a PermutationGroup or an FpGroup")
    found, st = _hom_isomorphism(G, H, isomorphism)
    if not isomorphism:
        return found
    return (found, None if st is None else _wrap(st))


def is_isomorphic(G, H):
    """Whether ``G`` and ``H`` are isomorphic."""
    return group_isomorphism(G, H, isomorphism=False)
