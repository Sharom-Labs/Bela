"""Rational function fields (``sympy.polys.fields``); they run in Rust
(``sympy_bela._sympy_bela.polys.fields``; ``field``, ``xfield`` and ``vfield`` are the
shared native operations)."""

from functools import reduce  # noqa: F401 - live source binding
from operator import add, ge, gt, le, lt, mul  # noqa: F401 - live source operators

from sympy_bela._sympy_bela import _native_install
from sympy_bela._sympy_bela.polys.fields import *
from sympy_bela._sympy_bela.polys.fields import (  # noqa: F401
    FracElement,
    FracField,
    field,
    vfield,
    xfield,
)
from sympy_bela.core.expr import Expr  # noqa: F401 - source coercion class
from sympy_bela.core.mod import Mod  # noqa: F401 - source power-generator matching
from sympy_bela.core.numbers import Exp1  # noqa: F401 - source exponential class
from sympy_bela.core.singleton import S  # noqa: F401 - source singleton identity
from sympy_bela.core.symbol import Symbol  # noqa: F401 - source constructor aliases
from sympy_bela.core.sympify import sympify  # noqa: F401 - source expression rebuilding
from sympy_bela.functions.elementary.exponential import ExpBase  # noqa: F401
from sympy_bela.polys._po3_views import FracElement, FracField, _install_family
from sympy_bela.polys.domains.fractionfield import FractionField  # noqa: F401
from sympy_bela.polys.domains.polynomialring import PolynomialRing  # noqa: F401
from sympy_bela.polys.orderings import lex  # noqa: F401
from sympy_bela.polys.polyerrors import CoercionFailed  # noqa: F401 - live source catch class
from sympy_bela.polys.rings import PolyElement, PolyRing  # noqa: F401 - live source constructors

_install_family()

from sympy_bela.utilities.magic import pollute  # noqa: F401 - source injected factories
