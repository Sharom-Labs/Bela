"""SymPy's ``Poly`` class (``sympy.polys.polytools.Poly``) over the native
``PolyRep``. The arithmetic and algorithms run in Rust; this module parses
SymPy's arguments and wraps the results."""

from __future__ import annotations

import functools
import re
import sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.polys.domains import _poly_domain
from sympy_bela.core import Basic, Integer, S, sympify
from sympy_bela.core import Expr as Expr
from sympy_bela.core.sympify import _sympy_converter
from sympy_bela.polys._poly_methods import _PolyMethods

_pt = _r.polys.polytools
_poly_basic = _r._poly_basic

__all__ = [
    "CC",
    "EX",
    "EXRAW",
    "FF",
    "GF",
    "LC",
    "LM",
    "LT",
    "QQ",
    "QQ_I",
    "RR",
    "ZZ",
    "ZZ_I",
    "AlgebraicField",
    "BasePolynomialError",
    "CRootOf",
    "CoercionFailed",
    "ComplexField",
    "ComplexRootOf",
    "ComputationFailed",
    "Domain",
    "DomainError",
    "ExactQuotientFailed",
    "ExpressionDomain",
    "FiniteField",
    "FractionField",
    "GeneratorsError",
    "GeneratorsNeeded",
    "IntegerRing",
    "IsomorphismFailed",
    "MultivariatePolynomialError",
    "NotAlgebraic",
    "NotInvertible",
    "NotReversible",
    "OptionError",
    "Poly",
    "PolynomialError",
    "PolynomialRing",
    "PurePoly",
    "RationalField",
    "RealField",
    "RefinementFailed",
    "RootOf",
    "RootSum",
    "UnificationFailed",
    "all_roots",
    "apart",
    "chebyshevt_poly",
    "chebyshevu_poly",
    "compose",
    "construct_domain",
    "content",
    "count_roots",
    "cyclotomic_poly",
    "degree",
    "degree_list",
    "discriminant",
    "div",
    "exquo",
    "gcdex",
    "half_gcdex",
    "hermite_poly",
    "hermite_prob_poly",
    "intervals",
    "invert",
    "jacobi_poly",
    "laguerre_poly",
    "legendre_poly",
    "minimal_polynomial",
    "minpoly",
    "monic",
    "nroots",
    "pdiv",
    "pexquo",
    "pquo",
    "prem",
    "primitive",
    "quo",
    "real_roots",
    "refine_root",
    "rem",
    "resultant",
    "rootof",
    "roots",
    "sqf_part",
    "terms_gcd",
    "total_degree",
]

BasePolynomialError = _r.BasePolynomialError
ExactQuotientFailed = _r.ExactQuotientFailed
CoercionFailed = _r.CoercionFailed
GeneratorsError = _r.GeneratorsError
GeneratorsNeeded = _r.GeneratorsNeeded
MultivariatePolynomialError = _r.MultivariatePolynomialError
OptionError = _r.OptionError
DomainError = _r.DomainError
NotInvertible = _r.NotInvertible
NotAlgebraic = _r.NotAlgebraic
RefinementFailed = _r.RefinementFailed


from .domains import (
    CC,
    EX,
    EXRAW,
    FF,
    GF,
    QQ,
    QQ_I,
    RR,
    ZZ,
    ZZ_I,
    AlgebraicField,
    ComplexField,
    Domain,
    ExpressionDomain,
    FiniteField,
    FractionField,
    IntegerRing,
    PolynomialRing,
    RationalField,
    RealField,
)
from .polyerrors import (
    IsomorphismFailed,
    NotReversible,
    PolynomialError,
    UnificationFailed,
)


def _domain_by_name(name):
    """The domain of a name such as ``'QQ[x,y]'``."""
    from sympy_bela._sympy_bela.polys.domains import _domain_from_spec

    return _domain_from_spec(*_domain_spec(name))


_re_composite = re.compile(r"^(ZZ_I|QQ_I|ZZ|QQ|RR|CC)([\[(])(.+)([\])])$")


def _domain_spec(domain):
    """``(kind, gens)`` for the native constructor, from SymPy's ``domain``
    option (a name like ``'QQ[y]'`` or a :class:`Domain`)."""
    if isinstance(domain, Domain):
        return domain._spec()
    if not isinstance(domain, str):
        raise NotImplementedError(f"domain {domain!r}")
    from sympy_bela._sympy_bela.polys.domains import _domain_name_spec

    return _domain_name_spec(domain)


def _gens_arg(gens):
    if len(gens) == 1 and hasattr(gens[0], "__iter__"):
        gens = tuple(gens[0])
    gens = tuple(sympify(g) for g in gens)
    if len(set(gens)) != len(gens):
        raise GeneratorsError(f"duplicated generators: {gens}")
    return gens


@functools.cache
def _iterable_function():
    from sympy_bela.utilities.iterables import iterable

    return iterable


def _iterable(i, exclude=(str, dict)):
    """``sympy.utilities.iterables.iterable``."""
    return _iterable_function()(i, exclude)


def _mixed(result):
    """The result of a binary operation of a ``Poly`` with a
    non-polynomial expression, with SymPy's deprecation warning."""
    if result is not NotImplemented:
        from sympy_bela.utilities.exceptions import sympy_deprecation_warning

        sympy_deprecation_warning(
            "Mixing Poly with non-polynomial expressions in binary operations "
            "is deprecated. Either explicitly convert the non-Poly operand to "
            "a Poly with as_poly() or convert the Poly to an Expr with "
            "as_expr().",
            deprecated_since_version="1.6",
            active_deprecations_target="deprecated-poly-nonpoly-binary-operations",
            stacklevel=4,
        )
    return result


class Poly(_PolyMethods, Basic):
    """``Poly(expr, *gens, domain=None)``: a polynomial in ``gens`` over a
    domain, as SymPy's ``Poly``: a ``Basic`` whose ``args`` are ``(expr,
    *gens)``. The arithmetic runs on the native representation ``_rep``;
    the expression node (with the domain as a private part of its
    identity) is made in Rust."""

    __slots__ = ("_rep",)
    is_Poly = True
    is_Expr = False
    is_commutative = True
    _op_priority = 10.001
    # Whether instances are PurePolys (their nodes' class).
    _pure = False

    @classmethod
    def _from_poly(cls, rep, opt):
        """``Poly._from_poly(rep, opt)``: the constructor under processed
        options (for the binding's polification of several polys)."""
        args = {k: opt[k] for k in ("domain", "field") if opt.get(k)}
        return cls.__new__(cls, rep, *opt.gens, **args)

    @classmethod
    def _new(cls, rep):
        return _poly_basic(rep, cls._pure)

    # -- attributes -----------------------------------------------------------

    @property
    def gens(self):
        return tuple(self._rep.gens())

    @property
    def domain(self):
        return _poly_domain(self._rep)

    @property
    def expr(self):
        return self.as_expr()

    @property
    def free_symbols(self):
        syms = set()
        monoms = self.monoms()
        for i, g in enumerate(self.gens):
            if any(m[i] for m in monoms):
                syms |= g.free_symbols
        return syms | self.free_symbols_in_domain

    @property
    def free_symbols_in_domain(self):
        name = self._rep.domain()
        if name == "EX":
            syms = set()
            for c in self.coeffs():
                syms |= c.free_symbols
            return syms
        m = _re_composite.match(name)
        if not m:
            return set()
        syms = set()
        for g in m.group(3).split(","):
            syms |= sympify(g).free_symbols
        return syms

    def __str__(self):
        return self._rep.str()

    __repr__ = __str__

    # -- generators -----------------------------------------------------------

    def _gen_to_level(self, gen):
        gens = self.gens
        if isinstance(gen, int):
            n = len(gens)
            if -n <= gen < n:
                return gen % n
            raise _r.PolynomialError(f"-{n} <= gen < {n} expected, got {gen}")
        gen = sympify(gen)
        if gen in gens:
            return gens.index(gen)
        raise _r.PolynomialError(f"a valid generator expected, got {gen}")

    # -- queries --------------------------------------------------------------

    @property
    def is_zero(self):
        return self._rep.is_zero()

    @property
    def is_one(self):
        return self == 1

    @property
    def is_ground(self):
        return all(sum(m) == 0 for m in self.monoms())

    @property
    def is_monic(self):
        return self.LC() == 1

    @property
    def is_univariate(self):
        return len(self.gens) == 1

    @property
    def is_multivariate(self):
        return len(self.gens) != 1

    @property
    def is_sqf(self):
        return self._rep.is_sqf()

    @property
    def is_irreducible(self):
        return self._rep.is_irreducible()

    @property
    def is_monomial(self):
        return len(self.terms()) <= 1 if not self.is_zero else True

    @property
    def is_linear(self):
        return all(sum(m) <= 1 for m in self.monoms())

    @property
    def is_quadratic(self):
        return all(sum(m) <= 2 for m in self.monoms())

    @property
    def is_homogeneous(self):
        return self.homogeneous_order() is not None

    @property
    def is_primitive(self):
        return self.content() == 1

    @property
    def is_cyclotomic(self):
        return self._rep.is_cyclotomic()

    @property
    def gen(self):
        return self.gens[0]

    @property
    def one(self):
        return Poly(S.One, *self.gens, domain=self.domain)

    @property
    def zero(self):
        return Poly(S.Zero, *self.gens, domain=self.domain)

    def copy(self):
        return self

    # -- conversion of operands ------------------------------------------------

    def _polify(self, g):
        """``_polifyit``'s conversion: ``g`` as a poly in this poly's
        generators, or ``None`` when it isn't one."""
        if isinstance(g, Poly):
            return g
        g = sympify(g)
        if getattr(g, "is_Matrix", False):
            # A matrix is no polynomial; it handles the operation itself.
            return NotImplemented
        try:
            if isinstance(g, Integer):
                return Poly(g, *self.gens, domain=self.domain)
            return Poly(g, *self.gens)
        except _r.PolynomialError:
            return None

    def _wrap(self, rep):
        return type(self)._new(rep)

    # -- arithmetic -----------------------------------------------------------

    def __add__(self, g):
        G = self._polify(g)
        if G is NotImplemented:
            return G
        if G is None:
            return _mixed(self.as_expr() + g)
        return self._wrap(self._rep.add(G._rep))

    def __radd__(self, g):
        G = self._polify(g)
        if G is NotImplemented:
            return G
        if G is None:
            return _mixed(g + self.as_expr())
        return self._wrap(G._rep.add(self._rep))

    def __sub__(self, g):
        G = self._polify(g)
        if G is NotImplemented:
            return G
        if G is None:
            return _mixed(self.as_expr() - g)
        return self._wrap(self._rep.sub(G._rep))

    def __rsub__(self, g):
        G = self._polify(g)
        if G is NotImplemented:
            return G
        if G is None:
            return _mixed(g - self.as_expr())
        return self._wrap(G._rep.sub(self._rep))

    def __mul__(self, g):
        G = self._polify(g)
        if G is NotImplemented:
            return G
        if G is None:
            return _mixed(self.as_expr() * g)
        return self._wrap(self._rep.mul(G._rep))

    def __rmul__(self, g):
        G = self._polify(g)
        if G is NotImplemented:
            return G
        if G is None:
            return _mixed(g * self.as_expr())
        return self._wrap(G._rep.mul(self._rep))

    def __pow__(self, n):
        if isinstance(n, int) and n >= 0:
            return self._wrap(self._rep.pow(n))
        n = sympify(n)
        if isinstance(n, Integer) and n >= 0:
            return self._wrap(self._rep.pow(int(n)))
        return NotImplemented

    def __neg__(self):
        return self._wrap(self._rep.neg())

    def __pos__(self):
        return self

    def __truediv__(self, g):
        return self.as_expr() / (g.as_expr() if isinstance(g, Poly) else g)

    def __rtruediv__(self, g):
        return g / self.as_expr()

    def _polified(self, g, method, op):
        """SymPy's ``_polifyit``: ``method`` of ``g`` as a poly, else the
        expression operation ``op`` (deprecated)."""
        G = self._polify(g)
        if G is NotImplemented:
            return G
        if G is None:
            return _mixed(getattr(self.as_expr(), op)(g))
        return getattr(self, method)(G)

    def __divmod__(self, g):
        return self._polified(g, "div", "__divmod__")

    def __mod__(self, g):
        return self._polified(g, "rem", "__mod__")

    def __floordiv__(self, g):
        return self._polified(g, "quo", "__floordiv__")

    def __rfloordiv__(self, g):
        return self._polify(g).quo(self)

    def __rmod__(self, g):
        return self._polify(g).rem(self)

    def __call__(self, *values):
        f = self
        for v in values:
            f = f.eval(v) if isinstance(f, Poly) else f
        return f

    # -- comparison -----------------------------------------------------------

    def __eq__(self, other):
        if not isinstance(other, Poly):
            try:
                other = Poly(other, *self.gens, domain=self.domain)
            except (_r.PolynomialError, NotImplementedError, TypeError, ValueError):
                return False
        return self._rep.same(other._rep)

    def __ne__(self, other):
        return not self == other

    def __hash__(self):
        return hash(("Poly", str(self)))

    def __bool__(self):
        return not self.is_zero


# The methods of the shared native table (`bela_native` `Poly.*`).
_r._native_install(Poly, "Poly")


# -- function-level polytools -----------------------------------------------


class ComputationFailed(BasePolynomialError):
    """SymPy's ``ComputationFailed``: a polynomial function was given
    expressions without generators."""

    def __init__(self, func, nargs, exc):
        self.func, self.nargs, self.exc = func, nargs, exc

    def __str__(self):
        if self.nargs is None:  # raised natively, with its message
            return self.exc
        # ``exc`` is the ``PolificationFailed`` (bela also passes the
        # expressions themselves).
        exprs = getattr(self.exc, "exprs", self.exc)
        args = ", ".join(map(str, exprs[: self.nargs]))
        return f"{self.func}({args}) failed without generators"


def _computation_failed(msg):
    """The ``ComputationFailed`` of a native operation's message
    (``"func(a, b) failed without generators"``)."""
    return ComputationFailed(msg.split("(", 1)[0], None, msg)


_polify_args = _pt._polify_args


def _out(result, polys):
    if polys or not isinstance(result, Poly):
        return result
    return result.as_expr()


from sympy_bela._sympy_bela.polys.polytools import (
    LC,
    LM,
    LT,
    all_roots,
    count_roots,
    degree,
    gcdex,
    half_gcdex,
    invert,
    nroots,
    real_roots,
    refine_root,
    resultant,
    total_degree,
)

# -- roots ----------------------------------------------------------------------


def __getattr__(name):
    if name in {"NoConvergence", "_NoConvergence"}:
        # Match the exception Rust raises without importing mpmath for exact work.
        try:
            from mpmath.libmp.libhyper import NoConvergence
        except ImportError:  # pragma: no cover
            NoConvergence = Exception
        globals().setdefault("NoConvergence", NoConvergence)
        globals().setdefault("_NoConvergence", NoConvergence)
        return globals()[name]
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}", name=name)


def __dir__():
    return sorted({*globals(), "NoConvergence", "_NoConvergence"})


class UnsolvableFactorError(BasePolynomialError):
    """SymPy's ``UnsolvableFactorError``: ``roots(strict=True)`` found
    factors it can't solve in radicals."""


from sympy_bela._sympy_bela.polys.polyroots import roots
from sympy_bela._sympy_bela.polys.specialpolys import (
    chebyshevt_poly,
    chebyshevu_poly,
    cyclotomic_poly,
    gegenbauer_poly,
    hermite_poly,
    hermite_prob_poly,
    jacobi_poly,
    laguerre_poly,
    legendre_poly,
    spherical_bessel_fn,  # noqa: F401 - sympy_bela.polys has kept it
)

intervals = _r._native_function("intervals", sys.modules[__name__])


from sympy_bela._sympy_bela.polys.partfrac import apart

# A Poly is a Basic in SymPy: sympify returns it as it is.
_sympy_converter[Poly] = lambda p: p

# -- minimal polynomials --------------------------------------------------------


def _minpoly_symbols(domain):
    """The symbols of a ``minimal_polynomial`` ground domain: ``[]`` for
    ``QQ``, the generators of a fraction field ``QQ(y, ...)``."""
    if isinstance(domain, Domain):
        domain = str(domain)
    if not isinstance(domain, str):
        raise NotImplementedError(f"minimal_polynomial over {domain!r}")
    from sympy_bela._sympy_bela.polys.domains import _domain_name_spec

    try:
        kind, gens = _domain_name_spec(domain)
    except OptionError:
        kind = None
    if kind == "QQ" and not gens:
        return []
    if kind in ("ZZ()", "QQ()"):
        return list(gens)
    raise NotImplementedError(f"minimal_polynomial over {domain}")


_algebraic_numbers_as_values = _r._native_function(
    "_algebraic_numbers_as_values", sys.modules[__name__]
)


from sympy_bela._sympy_bela.polys.polytools import minimal_polynomial, minpoly

# SymPy's private helpers of ``sympy.polys.numberfields.minpoly``.


def _choose_factor(factors, x, v, dom=QQ, prec=200, bound=5):
    """Return the factor having root ``v``."""
    if isinstance(factors[0], tuple):
        factors = [f[0] for f in factors]
    exprs = [f.as_expr() if isinstance(f, Poly) else sympify(f) for f in factors]
    i = _r._minpoly_choose_factor(exprs, sympify(x), sympify(v), _minpoly_symbols(dom))
    return factors[i]


def _separate_sq(p):
    """Eliminate the square roots of one gcd class from a sum of surds."""
    return _r._minpoly_separate_sq(sympify(p))


def _minpoly_op_algebraic_element(op, ex1, ex2, x, dom, mp1=None, mp2=None):
    """The minimal polynomial of ``op(ex1, ex2)`` (``op`` is ``Add`` or
    ``Mul``)."""
    from sympy_bela.core import Add, Mul

    if op is not Add and op is not Mul:
        raise NotImplementedError("option not available")
    mp1 = None if mp1 is None else sympify(mp1)
    mp2 = None if mp2 is None else sympify(mp2)
    return _r._minpoly_op(
        op is Add,
        sympify(ex1),
        sympify(ex2),
        sympify(x),
        _minpoly_symbols(dom),
        mp1,
        mp2,
    )


def _minpoly_groebner(ex, x, cls):
    """The minimal polynomial by the Groebner algorithm."""
    return _r._minpoly_groebner(sympify(ex), sympify(x))


# -- orthogonal polynomials (sympy/polys/orthopolys.py) ---------------------------


class PurePoly(Poly):
    """``PurePoly``: a polynomial whose generators are dummies (two
    PurePolys with the same coefficients are equal)."""

    __slots__ = ()
    _pure = True

    def __str__(self):
        return "Pure" + super().__str__()

    __repr__ = __str__

    def __eq__(self, other):
        if isinstance(other, Poly):
            # Compared ignoring the generators.
            return (
                len(self.gens) == len(other.gens) and self.as_dict() == other.as_dict()
            )
        return super().__eq__(other)

    def __hash__(self):
        return hash(("PurePoly", tuple(sorted(self.as_dict().items(), key=str))))

    @property
    def free_symbols(self):
        return self.free_symbols_in_domain


_sympy_converter[PurePoly] = lambda p: p
_r._register_more({"Poly": Poly, "PurePoly": PurePoly})


#: The sequences ``named_poly`` generates: the operation, and how it takes
#: the generator and the extra parameters.
_NAMED = {
    "jacobi": (2, lambda n, x, p, polys: jacobi_poly(n, *p, x, polys=polys)),
    "gegenbauer": (1, lambda n, x, p, polys: gegenbauer_poly(n, *p, x, polys=polys)),
    "chebyshevt": (0, lambda n, x, p, polys: chebyshevt_poly(n, x, polys=polys)),
    "chebyshevu": (0, lambda n, x, p, polys: chebyshevu_poly(n, x, polys=polys)),
    "hermite": (0, lambda n, x, p, polys: hermite_poly(n, x, polys=polys)),
    "hermite_prob": (0, lambda n, x, p, polys: hermite_prob_poly(n, x, polys=polys)),
    "legendre": (0, lambda n, x, p, polys: legendre_poly(n, x, polys=polys)),
    "laguerre": (1, lambda n, x, p, polys: laguerre_poly(n, x, *p, polys=polys)),
}


def named_poly(n, f, K, name, x, polys):
    """``named_poly(n, f, K, name, x, polys)`` for the sequences of
    ``orthopolys``: ``f`` is one of SymPy's ``dup_*`` generators (or its
    name), and ``K`` and ``name`` are SymPy's own for that sequence."""
    fname = f if isinstance(f, str) else getattr(f, "__name__", "")
    kind = fname.removeprefix("dup_")
    if kind not in _NAMED:
        raise NotImplementedError(f"named_poly of {fname}")
    count, op = _NAMED[kind]
    head, tail = x[0], [sympify(t) for t in x[1:]]
    if len(tail) != count:
        raise TypeError(f"dup_{kind} takes {count} extra parameter(s)")
    return op(n, head, tail, polys)


# Also retain the historical package-level polynomial matrix exports.
from sympy_bela._sympy_bela.polys.polytools import (
    compose,
    content,
    degree_list,
    discriminant,
    div,
    exquo,
    is_zero_dimensional,
    monic,
    pdiv,
    pexquo,
    pquo,
    prem,
    primitive,
    quo,
    reduced,
    rem,
    sqf_part,
    terms_gcd,
)
from sympy_bela._polymatrix import (  # noqa: F401
    MutablePolyDenseMatrix,
    MutablePolyMatrix,
    PolyMatrix,
)

# `from sympy.polys import polyconfig`.
# The names SymPy's package takes from the other submodules.
from . import (
    _submodule_names,
    polyconfig,  # noqa: F401
)
from ._groebner import GroebnerBasis, groebner
from ._polyfuncs import *
from ._submodule_names import *
from .constructor import construct_domain
from .polytools import *
from .rootoftools import ComplexRootOf, CRootOf, RootOf, RootSum, rootof

__all__ += _submodule_names.__all__
# SymPy's names imported above from the Rust bindings and _polyfuncs.
__all__ += [
    "GroebnerBasis",
    "cancel",
    "cofactors",
    "decompose",
    "factor",
    "factor_list",
    "gcd",
    "gcd_list",
    "gff_list",
    "groebner",
    "ground_roots",
    "is_zero_dimensional",
    "lcm",
    "lcm_list",
    "parallel_poly_from_expr",
    "poly",
    "reduced",
    "sqf",
    "sqf_list",
    "sturm",
    "subresultants",
    "trunc",
]

# The Galois groups of polynomials (Rust: polys::numberfields::galois).
from sympy_bela.polys.numberfields.galoisgroups import galois_group

__all__ += ["galois_group"]

from sympy_bela.polys.partfrac import apart_list, assemble_partfrac_list

__all__ += [
    "apart_list",
    "assemble_partfrac_list",
    "gff",
    "nth_power_roots_poly",
    "poly_from_expr",
    "sqf_norm",
]
