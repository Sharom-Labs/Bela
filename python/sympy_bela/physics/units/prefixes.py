"""Physical-unit prefixes backed by native Rust operators."""

import sys as _sys

from sympy_bela import _sympy_bela as _r

_units_prefix = _r._native_function("_units_prefix", _sys.modules[__name__])
_units_prefix_view = _r._native_function("_units_prefix_view", _sys.modules[__name__])
_units_prefix_binary = _r._native_function("_units_prefix_binary", _sys.modules[__name__])
_units_prefix_unit = _r._native_function("_units_prefix_unit", _sys.modules[__name__])
_units_prefix_many = _r._native_function("_units_prefix_many", _sys.modules[__name__])
from sympy_bela.core.expr import Expr
from sympy_bela.core.numbers import Integer as _Integer


class Prefix(Expr):
    __slots__ = ()
    _op_priority = 13.0
    is_commutative = True

    def __new__(cls, name, abbrev, exponent, base=_Integer(10), latex_repr=None):  # noqa: B008 - source default
        return _units_prefix(cls, name, abbrev, exponent, base, latex_repr)

    @property
    def name(self):
        return self.args[0]

    @property
    def abbrev(self):
        return self.args[1]

    @property
    def scale_factor(self):
        return _units_prefix_view(self, "scale")

    @property
    def base(self):
        return self.args[3]

    @property
    def _exponent(self):
        return self.args[2]

    @property
    def _latex_repr(self):
        return _units_prefix_view(self, "latex_repr")

    _name = name
    _abbrev = abbrev
    _scale_factor = scale_factor
    _base = base

    def _latex(self, printer):
        return _units_prefix_view(self, "latex")

    def __str__(self):
        return str(self.abbrev)

    def __repr__(self):
        return _units_prefix_view(self, "repr")

    def __mul__(self, other):
        value = _units_prefix_binary(self, other, "mul")
        return Expr.__mul__(self, other) if value is None else value

    def __truediv__(self, other):
        value = _units_prefix_binary(self, other, "div")
        return Expr.__truediv__(self, other) if value is None else value

    def __rtruediv__(self, other):
        return _units_prefix_binary(self, other, "rdiv")


def prefix_unit(unit, prefixes):
    return _units_prefix_unit(unit, prefixes)


_r._register_more({"Prefix": Prefix})

# SI and binary prefix declarations (not symbolic algorithms).
yotta = Prefix("yotta", "Y", 24)
zetta = Prefix("zetta", "Z", 21)
exa = Prefix("exa", "E", 18)
peta = Prefix("peta", "P", 15)
tera = Prefix("tera", "T", 12)
giga = Prefix("giga", "G", 9)
mega = Prefix("mega", "M", 6)
kilo = Prefix("kilo", "k", 3)
hecto = Prefix("hecto", "h", 2)
deca = Prefix("deca", "da", 1)
deci = Prefix("deci", "d", -1)
centi = Prefix("centi", "c", -2)
milli = Prefix("milli", "m", -3)
micro = Prefix("micro", "mu", -6, latex_repr=r"\mu")
nano = Prefix("nano", "n", -9)
pico = Prefix("pico", "p", -12)
femto = Prefix("femto", "f", -15)
atto = Prefix("atto", "a", -18)
zepto = Prefix("zepto", "z", -21)
yocto = Prefix("yocto", "y", -24)

PREFIXES = {
    "Y": yotta,
    "Z": zetta,
    "E": exa,
    "P": peta,
    "T": tera,
    "G": giga,
    "M": mega,
    "k": kilo,
    "h": hecto,
    "da": deca,
    "d": deci,
    "c": centi,
    "m": milli,
    "mu": micro,
    "n": nano,
    "p": pico,
    "f": femto,
    "a": atto,
    "z": zepto,
    "y": yocto,
}

kibi = Prefix("kibi", "Ki", 10, 2)
mebi = Prefix("mebi", "Mi", 20, 2)
gibi = Prefix("gibi", "Gi", 30, 2)
tebi = Prefix("tebi", "Ti", 40, 2)
pebi = Prefix("pebi", "Pi", 50, 2)
exbi = Prefix("exbi", "Ei", 60, 2)

BIN_PREFIXES = {"Ki": kibi, "Mi": mebi, "Gi": gibi, "Ti": tebi, "Pi": pebi, "Ei": exbi}
