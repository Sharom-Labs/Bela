"""Integration by hand-style rules (``sympy.integrals.manualintegrate``).

``integral_steps`` returns a tree of ``Rule`` objects and ``manualintegrate``
evaluates it; the rules, their selection and evaluation are in Rust
(``bela_integrals::manual``). The rule classes here are shells over
the native rule, with SymPy's names and hierarchy.
"""

import sys
from abc import ABC, abstractmethod, update_abstractmethods
from dataclasses import dataclass, make_dataclass
from typing import NamedTuple

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Basic, Expr, Integer, Symbol, Wild, sympify  # noqa: F401 -- live source bindings
from sympy_bela.core.cache import cacheit
from sympy_bela.functions.elementary.trigonometric import (  # noqa: F401 -- live source bindings
    cos,
    cot,
    csc,
    sec,
    sin,
    tan,
)
from sympy_bela.utilities.misc import debug as debug  # noqa: PLC0414 - live source global

__all__ = [
    "IntegralInfo",
    "Rule",
    "find_substitutions",
    "integral_steps",
    "manual_diff",
    "manual_subs",
    "manualintegrate",
    "rewrites_rule",
]


class IntegralInfo(NamedTuple):
    integrand: Basic
    symbol: Basic


@dataclass
class Rule(ABC):
    """A step of ``integral_steps``: SymPy's rule dataclasses, evaluated by
    the native rule of the same class and fields."""

    _bela_manual_rule = True

    integrand: "Expr"
    variable: "Symbol"

    @abstractmethod
    def eval(self) -> "Expr":
        pass

    @abstractmethod
    def contains_dont_know(self) -> bool:
        pass


@dataclass
class AtomicRule(Rule, ABC):
    """A simple rule that does not depend on other rules"""


_r._native_install(AtomicRule, "AtomicRule")
update_abstractmethods(AtomicRule)


@dataclass
class TrigRule(AtomicRule, ABC):
    pass


@dataclass
class HyperbolicRule(AtomicRule, ABC):
    pass


@dataclass
class OrthogonalPolyRule(AtomicRule, ABC):
    n: "Expr"


@dataclass
class IRule(AtomicRule, ABC):
    a: "Expr"
    b: "Expr"


# (class name, base) for each concrete rule.
_RULES = [
    ("RewriteRule", Rule),
    ("ConstantRule", AtomicRule),
    ("ConstantTimesRule", Rule),
    ("PowerRule", AtomicRule),
    ("NestedPowRule", AtomicRule),
    ("AddRule", Rule),
    ("URule", Rule),
    ("PartsRule", Rule),
    ("CyclicPartsRule", Rule),
    ("SinRule", TrigRule),
    ("CosRule", TrigRule),
    ("SecTanRule", TrigRule),
    ("CscCotRule", TrigRule),
    ("Sec2Rule", TrigRule),
    ("Csc2Rule", TrigRule),
    ("SinhRule", HyperbolicRule),
    ("CoshRule", HyperbolicRule),
    ("ExpRule", AtomicRule),
    ("ReciprocalRule", AtomicRule),
    ("ArcsinRule", AtomicRule),
    ("ArcsinhRule", AtomicRule),
    ("ReciprocalSqrtQuadraticRule", AtomicRule),
    ("SqrtQuadraticDenomRule", AtomicRule),
    ("SqrtQuadraticRule", AtomicRule),
    ("AlternativeRule", Rule),
    ("DontKnowRule", Rule),
    ("DerivativeRule", AtomicRule),
    ("CompleteSquareRule", "RewriteRule"),
    ("PiecewiseRule", Rule),
    ("HeavisideRule", Rule),
    ("DiracDeltaRule", AtomicRule),
    ("TrigSubstitutionRule", Rule),
    ("ArctanRule", AtomicRule),
    ("JacobiRule", OrthogonalPolyRule),
    ("GegenbauerRule", OrthogonalPolyRule),
    ("ChebyshevTRule", OrthogonalPolyRule),
    ("ChebyshevURule", OrthogonalPolyRule),
    ("LegendreRule", OrthogonalPolyRule),
    ("HermiteRule", OrthogonalPolyRule),
    ("LaguerreRule", OrthogonalPolyRule),
    ("AssocLaguerreRule", OrthogonalPolyRule),
    ("CiRule", IRule),
    ("ChiRule", IRule),
    ("EiRule", IRule),
    ("SiRule", IRule),
    ("ShiRule", IRule),
    ("LiRule", IRule),
    ("ErfRule", AtomicRule),
    ("FresnelCRule", AtomicRule),
    ("FresnelSRule", AtomicRule),
    ("PolylogRule", AtomicRule),
    ("UpperGammaRule", AtomicRule),
    ("EllipticFRule", AtomicRule),
    ("EllipticERule", AtomicRule),
]

_FIELDS = dict(_r._rule_schemas())
_CLASSES = {}
for _name, _base in sorted(_RULES, key=lambda r: r[0] != "RewriteRule"):
    _base = _CLASSES.get(_base, _base) if isinstance(_base, str) else _base
    _ns = {"__module__": __name__, "_bela_manual_rule": _name}
    _cls = make_dataclass(
        _name, [(f, "Expr") for f in _FIELDS[_name]], bases=(_base,), namespace=_ns
    )
    _r._native_install(_cls, _name)
    update_abstractmethods(_cls)
    _CLASSES[_name] = _cls
globals().update(_CLASSES)
__all__ += [n for n in _CLASSES if n not in __all__]
__all__ += ["AtomicRule", "HyperbolicRule", "IRule", "OrthogonalPolyRule", "TrigRule"]


def _wrap(native):
    """The native rule as an instance of its class."""
    cls = _CLASSES[native.name]
    return cls(
        *(native.field(n) for n in ("integrand", "variable", *_FIELDS[native.name]))
    )


add_rule = _r._native_function("add_rule", sys.modules[__name__])
cancel_rule = _r._native_function("cancel_rule", sys.modules[__name__])
constant_rule = _r._native_function("constant_rule", sys.modules[__name__])
derivative_rule = _r._native_function("derivative_rule", sys.modules[__name__])
dirac_delta_rule = _r._native_function("dirac_delta_rule", sys.modules[__name__])
distribute_expand_rule = _r._native_function(
    "distribute_expand_rule", sys.modules[__name__]
)
exp_rule = _r._native_function("exp_rule", sys.modules[__name__])
fallback_rule = _r._native_function("fallback_rule", sys.modules[__name__])
heaviside_rule = _r._native_function("heaviside_rule", sys.modules[__name__])
hyperbolic_rule = _r._native_function("hyperbolic_rule", sys.modules[__name__])
inverse_trig_rule = _r._native_function("inverse_trig_rule", sys.modules[__name__])
mul_rule = _r._native_function("mul_rule", sys.modules[__name__])
nested_pow_rule = _r._native_function("nested_pow_rule", sys.modules[__name__])
orthogonal_poly_rule = _r._native_function(
    "orthogonal_poly_rule", sys.modules[__name__]
)
partial_fractions_rule = _r._native_function(
    "partial_fractions_rule", sys.modules[__name__]
)
parts_rule = _r._native_function("parts_rule", sys.modules[__name__])
power_rule = _r._native_function("power_rule", sys.modules[__name__])
quadratic_denom_rule = _r._native_function(
    "quadratic_denom_rule", sys.modules[__name__]
)
special_function_rule = _r._native_function(
    "special_function_rule", sys.modules[__name__]
)
sqrt_linear_rule = _r._native_function("sqrt_linear_rule", sys.modules[__name__])
sqrt_quadratic_rule = _r._native_function("sqrt_quadratic_rule", sys.modules[__name__])
substitution_rule = _r._native_function("substitution_rule", sys.modules[__name__])
trig_cotcsc_rule = _r._native_function("trig_cotcsc_rule", sys.modules[__name__])
trig_expand_rule = _r._native_function("trig_expand_rule", sys.modules[__name__])
trig_powers_products_rule = _r._native_function(
    "trig_powers_products_rule", sys.modules[__name__]
)
trig_product_rule = _r._native_function("trig_product_rule", sys.modules[__name__])
trig_rule = _r._native_function("trig_rule", sys.modules[__name__])
trig_sincos_rule = _r._native_function("trig_sincos_rule", sys.modules[__name__])
trig_sindouble_rule = _r._native_function("trig_sindouble_rule", sys.modules[__name__])
trig_substitution_rule = _r._native_function(
    "trig_substitution_rule", sys.modules[__name__]
)
trig_tansec_rule = _r._native_function("trig_tansec_rule", sys.modules[__name__])


def _parts_rule(integrand, symbol):
    return _r._parts_rule(sympify(integrand), sympify(symbol))


manualintegrate = _r._native_function("manualintegrate", sys.modules[__name__])
integral_steps = _r._native_function("integral_steps", sys.modules[__name__])

find_substitutions = _r._native_function("find_substitutions", sys.modules[__name__])
manual_subs = _r._native_function("manual_subs", sys.modules[__name__])
manual_diff = _r._native_function("manual_diff", sys.modules[__name__])

heaviside_pattern = _r._native_function("heaviside_pattern", sys.modules[__name__])
make_wilds = cacheit(_r._native_function("make_wilds", sys.modules[__name__]))
sincos_pattern = cacheit(_r._native_function("sincos_pattern", sys.modules[__name__]))
tansec_pattern = cacheit(_r._native_function("tansec_pattern", sys.modules[__name__]))
cotcsc_pattern = cacheit(_r._native_function("cotcsc_pattern", sys.modules[__name__]))

rewrites_rule = _r._native_function("rewrites_rule", sys.modules[__name__])
uncurry = _r._native_function("manualintegrate.uncurry", sys.modules[__name__])
multiplexer = _r._native_function("manualintegrate.multiplexer", sys.modules[__name__])
trig_rewriter = _r._native_function("manualintegrate.trig_rewriter", sys.modules[__name__])
rewriter = _r._native_function("manualintegrate.rewriter", sys.modules[__name__])
