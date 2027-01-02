"""The Risch algorithm (``sympy.integrals.risch``); the algorithms are in
Rust (``bela_integrals::risch``). This module has the class shells
(``DifferentialExtension``, ``DecrementLevel``, ``NonElementaryIntegral``)
and the functions, which convert their arguments and call into Rust."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Dummy, sympify

from .integrals import Integral

__all__ = [
    "DecrementLevel",
    "DifferentialExtension",
    "NonElementaryIntegral",
    "NonElementaryIntegralException",
    "as_poly_1t",
    "canonical_representation",
    "derivation",
    "frac_in",
    "gcdex_diophantine",
    "get_case",
    "hermite_reduce",
    "integer_powers",
    "integrate_hyperexponential",
    "integrate_hyperexponential_polynomial",
    "integrate_hypertangent_polynomial",
    "integrate_nonlinear_no_specials",
    "integrate_primitive",
    "integrate_primitive_polynomial",
    "laurent_series",
    "polynomial_reduce",
    "recognize_derivative",
    "recognize_log_derivative",
    "residue_reduce",
    "residue_reduce_derivation",
    "residue_reduce_to_basic",
    "risch_integrate",
    "splitfactor",
    "splitfactor_sqf",
    "update_sets",
]

NonElementaryIntegralException = _r.NonElementaryIntegralException
_diffext_build = _r._native_function("_diffext_build", sys.modules[__name__])


def _rep(p):
    """The native value of an argument: a poly's rep, else sympified."""
    if getattr(p, "is_Poly", False):
        return p._rep
    if isinstance(p, tuple):
        return tuple(_rep(i) for i in p)
    if isinstance(p, list):
        return [_rep(i) for i in p]
    return sympify(p)


def _wrap(v):
    """Native results as bela objects: ``PolyRep`` as ``Poly``,
    ``PolyMatrixRep`` as ``PolyMatrix``, recursively."""
    if isinstance(v, _r.PolyRep):
        from sympy_bela.polys import Poly

        return Poly._new(v)
    if isinstance(v, _r.PolyMatrixRep):
        from sympy_bela._polymatrix import PolyMatrix

        return PolyMatrix._new(v)
    if isinstance(v, tuple):
        return tuple(_wrap(i) for i in v)
    if isinstance(v, list):
        return [_wrap(i) for i in v]
    return v


def _z(z):
    return None if z is None else sympify(z)


class NonElementaryIntegral(Integral):
    """An ``Integral`` proven to have no elementary antiderivative.

    An antiderivative made from elementary functions and the functions in the
    integrand is excluded. One with other functions may exist: the integral of
    ``sin(x)/x`` is ``Si(x)``.

    With symbols as parameters, the proof is for general values of them: for
    values without an algebraic relation between them. It says nothing about
    special values: ``x**m*exp(x)`` has no elementary antiderivative for a
    general ``m``, but it has one for ``m = 2``.

    ``integrate(f, x)`` returns one where no method finds an antiderivative, not
    even one with special functions, and there is a proof. A plain ``Integral``
    makes no claim: there may be an elementary antiderivative or not.

    One that you make yourself, as ``NonElementaryIntegral(f, x)``, is your own
    claim: nothing checks it.

    It is equal to the ``Integral`` with the same arguments; ``is_elementary``,
    which is ``False`` here, tells them apart. Anything that changes the integral, such as a value for a
    parameter, gives an ``Integral`` without the claim.
    """

    __slots__ = ()

    @property
    def func(self):
        """``Integral``: other arguments don't have the claim."""
        return Integral

    @property
    def is_elementary(self):
        """``False`` for an indefinite integral, and ``None`` for a definite one:
        see ``Integral.is_elementary``.
        """
        return False if all(len(xab) == 1 for xab in self.limits) else None


_r._register_more({"NonElementaryIntegral": NonElementaryIntegral})


_ATTRS = (
    "f",
    "x",
    "T",
    "D",
    "fa",
    "fd",
    "Tfuncs",
    "backsubs",
    "exts",
    "extargs",
    "cases",
    "case",
    "t",
    "d",
    "newf",
    "level",
    "ts",
    "dummy",
)


def _tfunc(f):
    """A ``Tfuncs`` entry as ``(variable, body, str)``."""
    from sympy_bela.lambda_function import Lambda

    if isinstance(f, Lambda):
        return (f.variables[0], f.expr, str(f))
    i = Dummy("i")
    return (i, f(i), getattr(f, "__name__", None) or str(f))


class DifferentialExtension:
    """The tower of monomials ``x, t0, t1, ...`` an integrand is a rational
    function in, with their derivations, built from ``f`` and ``x`` or given
    with ``extension``."""

    __slots__ = ("_de", "_tfuncs")

    def __init__(
        self,
        f=None,
        x=None,
        handle_first="log",
        dummy=False,
        extension=None,
        rewrite_complex=None,
    ):
        self._tfuncs = None
        if extension:
            if "D" not in extension:
                raise ValueError(
                    "At least the key D must be included with the extension flag "
                    "to DifferentialExtension."
                )
            e = extension
            tf = e.get("Tfuncs")
            self._tfuncs = None if tf is None else list(tf)
            self._de = _r.DiffExtRep.from_extension(
                d=[p._rep for p in e["D"]],
                t=e.get("T"),
                x=e.get("x"),
                f=e.get("f"),
                fa=None if e.get("fa") is None else e["fa"]._rep,
                fd=None if e.get("fd") is None else e["fd"]._rep,
                tfuncs=None if tf is None else [_tfunc(i) for i in tf],
                backsubs=e.get("backsubs"),
                exts=e.get("exts"),
                extargs=e.get("extargs"),
                newf=e.get("newf"),
                dummy=e.get("dummy"),
            )
            return
        if f is None or x is None:
            raise ValueError("Either both f and x or a manual extension must be given.")
        if handle_first not in ("log", "exp"):
            raise ValueError(
                f"handle_first must be 'log' or 'exp', not {handle_first}."
            )
        self._de = _diffext_build(
            sympify(f), sympify(x), handle_first, bool(dummy), rewrite_complex
        )

    def __getattr__(self, attr):
        if attr.startswith("_") and attr != "_important_attrs":
            raise AttributeError(attr)
        if attr == "ts":
            return None
        if attr not in _ATTRS:
            raise AttributeError(f"{self!r} has no attribute {attr!r}")
        if attr == "Tfuncs":
            if self._tfuncs is not None:
                return self._tfuncs
            v = self._de.get("Tfuncs")
            if v is None:
                return None
            from sympy_bela.lambda_function import Lambda

            return [Lambda(i, b) for i, b in v]
        return _wrap(self._de.get(attr))

    @property
    def _important_attrs(self):
        return (
            self.fa,
            self.fd,
            self.D,
            self.T,
            self.Tfuncs,
            self.backsubs,
            self.exts,
            self.extargs,
        )

    def __repr__(self):
        return self._de.repr()

    def __str__(self):
        return self._de.str()

    def __eq__(self, other):
        if not isinstance(other, DifferentialExtension):
            return NotImplemented
        return self._de.same(other._de)

    __hash__ = None

    def reset(self):
        raise NotImplementedError("DifferentialExtension.reset")


class DecrementLevel:
    """A context manager decrementing the level of a
    ``DifferentialExtension`` (and incrementing it again on exit).

    A slotted Python object, as in SymPy; its methods are the shared native
    operations (``docs/design/general-capabilities.md``)."""

    __slots__ = ("DE",)


_r._native_install(DecrementLevel, "DecrementLevel")


integer_powers = _r._native_function("risch.integer_powers", sys.modules[__name__])

gcdex_diophantine = _r._native_function(
    "risch.gcdex_diophantine", sys.modules[__name__]
)


as_poly_1t = _r._native_function("risch.as_poly_1t", sys.modules[__name__])

get_case = _r._native_function("risch.get_case", sys.modules[__name__])


derivation = _r._native_function("risch.derivation", sys.modules[__name__])
splitfactor = _r._native_function("risch.splitfactor", sys.modules[__name__])
splitfactor_sqf = _r._native_function("risch.splitfactor_sqf", sys.modules[__name__])
canonical_representation = _r._native_function(
    "risch.canonical_representation", sys.modules[__name__]
)
hermite_reduce = _r._native_function("risch.hermite_reduce", sys.modules[__name__])
polynomial_reduce = _r._native_function(
    "risch.polynomial_reduce", sys.modules[__name__]
)
recognize_derivative = _r._native_function(
    "risch.recognize_derivative", sys.modules[__name__]
)
recognize_log_derivative = _r._native_function(
    "risch.recognize_log_derivative", sys.modules[__name__]
)

laurent_series = _r._native_function("risch.laurent_series", sys.modules[__name__])
residue_reduce = _r._native_function("risch.residue_reduce", sys.modules[__name__])
residue_reduce_to_basic = _r._native_function(
    "risch.residue_reduce_to_basic", sys.modules[__name__]
)
residue_reduce_derivation = _r._native_function(
    "risch.residue_reduce_derivation", sys.modules[__name__]
)
integrate_primitive_polynomial = _r._native_function(
    "risch.integrate_primitive_polynomial", sys.modules[__name__]
)
integrate_primitive = _r._native_function(
    "risch.integrate_primitive", sys.modules[__name__]
)
integrate_hyperexponential_polynomial = _r._native_function(
    "risch.integrate_hyperexponential_polynomial", sys.modules[__name__]
)
integrate_hyperexponential = _r._native_function(
    "risch.integrate_hyperexponential", sys.modules[__name__]
)
integrate_hypertangent_polynomial = _r._native_function(
    "risch.integrate_hypertangent_polynomial", sys.modules[__name__]
)
integrate_nonlinear_no_specials = _r._native_function(
    "risch.integrate_nonlinear_no_specials", sys.modules[__name__]
)
risch_integrate = _r._native_function("risch.risch_integrate", sys.modules[__name__])
frac_in = _r._native_function("risch.frac_in", sys.modules[__name__])
_r._native_install(DifferentialExtension, "DifferentialExtension")

update_sets = _r._native_function("update_sets", sys.modules[__name__])
