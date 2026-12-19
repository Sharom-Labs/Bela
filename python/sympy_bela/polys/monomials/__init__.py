"""Monomials: shared kernels and ordinary slotted object storage."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela._sympy_bela.polys.monomials import (
    MonomialOps as MonomialOps,
)
from sympy_bela._sympy_bela.polys.monomials import (
    _MonomialState as _MonomialState,
)
from sympy_bela._sympy_bela.polys.monomials import (
    itermonomials as itermonomials,
)
from sympy_bela._sympy_bela.polys.monomials import (
    monomial_count as monomial_count,
)
from sympy_bela._sympy_bela.polys.monomials import (
    monomial_divides as monomial_divides,
)
from sympy_bela._sympy_bela.polys.monomials import (
    monomial_max as monomial_max,
)
from sympy_bela._sympy_bela.polys.monomials import (
    monomial_min as monomial_min,
)
from sympy_bela.core import Mul, Tuple, sympify  # noqa: F401 - live source bindings
from sympy_bela.polys.polyerrors import ExactQuotientFailed  # noqa: F401
from sympy_bela.polys.polyutils import PicklableWithSlots, dict_from_expr  # noqa: F401
from sympy_bela.utilities.iterables import iterable  # noqa: F401 - live source binding


class Monomial(PicklableWithSlots):
    """A product of powers, optionally retaining its generators."""

    __slots__ = ("exponents", "gens")


_r._native_install(Monomial, "Monomial")

monomial_mul = _r._native_function("monomial_mul", _sys.modules[__name__])
monomial_ldiv = _r._native_function("monomial_ldiv", _sys.modules[__name__])
monomial_div = _r._native_function("monomial_div", _sys.modules[__name__])
monomial_pow = _r._native_function("monomial_pow", _sys.modules[__name__])
monomial_gcd = _r._native_function("monomial_gcd", _sys.modules[__name__])
monomial_lcm = _r._native_function("monomial_lcm", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
monomial_deg = _r._native_function("monomial_deg", _sys.modules[__name__])
