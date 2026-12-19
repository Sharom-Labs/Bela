"""More methods of ``Poly`` (``sympy.polys.polytools.Poly``): terms in an
order and their leading and last parts, generators injected into or
ejected from the domain, slices, shifts, Sturm sequences. Each is a thin
call into Rust (``sympy_bela._sympy_bela.polys.polytools``) or a composition of
``Poly``'s own methods."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core import sympify
from sympy_bela.polys.monomials import Monomial

_pt = _r.polys.polytools


class _PolyMethods:
    """Mixed into ``Poly``."""

    __slots__ = ()

    def __reduce__(self):
        return (_unpickle, (type(self), self.as_expr(), self.gens, self.domain))

    @property
    def rep(self):
        return _r.polys.polyclasses._from_poly(self._rep)

    @classmethod
    def new(cls, rep, *gens):
        """Construct :class:`Poly` instance from raw representation."""
        from sympy_bela.polys.polyclasses import DMP
        from sympy_bela.polys.polyerrors import PolynomialError

        if not isinstance(rep, DMP):
            raise PolynomialError(f"invalid polynomial representation: {rep}")
        if rep.lev != len(gens) - 1:
            raise PolynomialError(f"invalid arguments: {rep}, {gens}")
        return cls._new(_r.polys.polyclasses._to_poly(rep, list(gens)))

    def per(f, rep, gens=None, remove=None):
        """Create a Poly out of the given representation."""
        if gens is None:
            gens = f.gens
        if remove is not None:
            gens = gens[:remove] + gens[remove + 1 :]
            if not gens:
                return f.rep.dom.to_sympy(rep)
        return f.__class__.new(rep, *gens)

    def _per(self, dmp):
        """The poly of a ``DMP`` in this poly's generators."""
        return self._wrap(_r.polys.polyclasses._to_poly(dmp, list(self.gens)))

    def LM(self, order=None):
        return Monomial(self.monoms(order)[0], self.gens)

    def EM(self, order=None):
        return Monomial(self.monoms(order)[-1], self.gens)

    def LT(self, order=None):
        monom, coeff = self.terms(order)[0]
        return Monomial(monom, self.gens), coeff

    def ET(self, order=None):
        monom, coeff = self.terms(order)[-1]
        return Monomial(monom, self.gens), coeff

    def _unify(self, g):
        """``(dom, per, F, G)``: both polys' representations over the
        unified generators and domain."""
        from sympy_bela.polys.polyerrors import CoercionFailed, UnificationFailed

        if not getattr(g, "is_Poly", False):
            g = sympify(g)
            try:
                c = self.domain.from_sympy(g)
            except CoercionFailed:
                raise UnificationFailed(f"Cannot unify {self} with {g}") from None
            return self.domain, self._per, self.rep, self.rep.ground_new(c)
        try:
            F, G = self.unify(g)
        except _r.PolynomialError as e:
            raise UnificationFailed(str(e)) from None
        return F.domain, F._per, F.rep, G.rep

    def galois_group(self, by_name=False, max_tries=30, randomize=False):
        """The Galois group of ``self`` (irreducible over ``QQ``, of degree up
        to 6) and whether it is in the alternating group."""
        from sympy_bela.polys.numberfields.galoisgroups import _group

        n, name, alt = _pt._poly_galois_group(self._rep, max_tries, randomize)
        G = _group(n, name)
        return (G if by_name else G.get_perm_group()), alt

    def simplify(self, **kwargs):
        """``Basic.simplify``: ``simplify(self, **kwargs)``."""
        from sympy_bela.simplify.simplify import simplify

        return simplify(self, **kwargs)

    def __abs__(self):
        return self.abs()

    def __rdivmod__(self, g):
        return self._polify(g).div(self)

    def termwise(self, func, *gens, **args):
        terms = {}
        for monom, coeff in self.terms():
            result = func(monom, coeff)
            if isinstance(result, tuple):
                monom, coeff = result
            else:
                coeff = result
            if coeff:
                if monom in terms:
                    raise _r.PolynomialError(f"{monom} monomial was generated twice")
                terms[monom] = coeff
        return type(self).from_dict(terms, *(gens or self.gens), **args)


def _unpickle(cls, expr, gens, domain):
    """A pickled ``Poly``: its expression in its generators over its
    domain."""
    return cls(expr, *gens, domain=domain)
