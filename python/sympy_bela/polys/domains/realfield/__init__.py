"""SymPy's ``RealField`` and ``RR`` (``sympy.polys.domains.realfield``).

The elements are mpmath ``mpf``s of a context at the field's precision, as
in SymPy; the helpers here make them for the native domain."""

from sympy_bela.polys.domains.characteristiczero import CharacteristicZero
from sympy_bela.polys.domains.domain import _native_attrs
from sympy_bela.polys.domains.field import Field
from sympy_bela.polys.domains.simpledomain import SimpleDomain

__all__ = ["RealField"]


class RealField(Field, CharacteristicZero, SimpleDomain):
    """Real floats of a precision: ``RealField(prec=53, dps=None)``."""

    __slots__ = ()
    _kind = "RR"
    rep = "RR"
    alias = "RR"


_contexts = {}


def _mpmath_module():
    if "mpmath" not in globals():
        import mpmath

        globals().setdefault("mpmath", mpmath)
    return globals()["mpmath"]


def _context(prec):
    ctx = _contexts.get(prec)
    if ctx is None:
        ctx = _contexts[prec] = _mpmath_module().MPContext()
        ctx.prec = prec
    return ctx


def _make_mpf(prec, t):
    return _context(prec).make_mpf(t)


def _make_mpc(prec, re, im):
    return _context(prec).make_mpc((re, im))


def _rr_new(prec, *args):
    return _context(prec).mpf(
        *(int(a) if type(a).__name__ == "Integer" else a for a in args)
    )


def _cc_new(prec, *args):
    return _context(prec).mpc(*args)


def _dtype(prec, complex_):
    ctx = _context(prec)
    return ctx.mpc if complex_ else ctx.mpf


def _tolerance(prec, complex_=False):
    ctx = _context(prec)
    return (ctx.mpc if complex_ else ctx.mpf)(1) / max(2**prec // 200, 99)


RR = RealField()


_native_attrs(RealField, "dps", "precision", "tolerance", "has_default_precision")


def __getattr__(name):
    if name == "mpmath":
        return _mpmath_module()
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}", name=name)


def __dir__():
    return sorted({*globals(), "mpmath"})
