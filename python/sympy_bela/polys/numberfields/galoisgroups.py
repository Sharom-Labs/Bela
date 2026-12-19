"""SymPy's ``sympy.polys.numberfields.galoisgroups``: Galois groups of
polynomials of degree up to 6; the computation is Rust
(``bela_polytools::numberfields::galois``)."""

import sympy_bela._sympy_bela as _r

__all__ = ["galois_group"]

_pt = _r.polys.polytools


class GaloisGroupException(Exception): ...


class MaxTriesException(GaloisGroupException): ...


def _group(n, name):
    """The member of ``S<n>TransitiveSubgroups`` named ``name``."""
    from sympy_bela.combinatorics import galois

    return getattr(getattr(galois, f"S{n}TransitiveSubgroups"), name)


def tschirnhausen_transformation(
    T, max_coeff=10, max_tries=30, history=None, fixed_order=True
):
    """``(A, U)``: ``U`` the minimal polynomial of ``A(theta)`` for a root
    ``theta`` of ``T``, squarefree."""
    from sympy_bela.core import Dummy
    from sympy_bela.polys import Poly

    A, U = _pt._poly_tschirnhausen(
        T._rep, max_coeff, max_tries, fixed_order, Dummy("X")
    )
    if history is not None:
        history.add(T.rep)
    return Poly._new(A), Poly._new(U)


def _degree(method, T, max_tries, randomize):
    name, alt = _pt._galois_group_degree(method, T._rep, max_tries, randomize)
    return _group(T.degree(), name), alt


def _galois_group_degree_4_root_approx(T, max_tries=30, randomize=False):
    """The Galois group of a monic quartic over ``ZZ``, by resolvents
    computed from approximations of the roots."""
    return _degree("4_root_approx", T, max_tries, randomize)


def _galois_group_degree_5_hybrid(T, max_tries=30, randomize=False):
    """The Galois group of a monic quintic over ``ZZ``, by a resolvent of
    the lookup table and one computed numerically."""
    return _degree("5_hybrid", T, max_tries, randomize)


def galois_group(f, *gens, by_name=False, max_tries=30, randomize=False, **args):
    """The Galois group of the polynomial ``f`` (of degree up to 6), and
    whether it is contained in the alternating group."""
    from sympy_bela.polys.polytools import _poly_from_expr

    F, _ = _poly_from_expr("galois_group", f, gens, args)
    return F.galois_group(by_name=by_name, max_tries=max_tries, randomize=randomize)
