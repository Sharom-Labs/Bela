"""Smith and Hermite normal forms of a ``Matrix``
(``sympy.matrices.normalforms``): conversions around
``sympy_bela.polys.matrices.normalforms``, whose algorithms are in Rust.

The glue follows SymPy 1.14's ``sympy/matrices/normalforms.py``, Copyright
(c) SymPy Development Team, BSD-3-Clause.
"""

from __future__ import annotations

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.polys import Poly
from sympy_bela.polys.domains import ZZ  # noqa: F401 — retained native source global
from sympy_bela.polys.matrices import DomainMatrix  # noqa: F401 — retained native source global
from sympy_bela.polys.matrices.normalforms import hermite_normal_form as _hnf  # noqa: F401
from sympy_bela.polys.matrices.normalforms import invariant_factors as _invf
from sympy_bela.polys.matrices.normalforms import is_smith_normal_form as _is_snf
from sympy_bela.polys.matrices.normalforms import smith_normal_decomp as _snd  # noqa: F401
from sympy_bela.polys.matrices.normalforms import smith_normal_form as _snf  # noqa: F401

_to_domain = _r._native_function("_to_domain", _sys.modules[__name__])


def is_smith_normal_form(m, domain=None):
    """Checks that the matrix is in Smith Normal Form"""
    return _is_snf(_to_domain(m, domain))


def invariant_factors(m, domain=None):
    """Return the tuple of abelian invariants for a matrix `m`
    (as in the Smith-Normal form)"""
    dM = _to_domain(m, domain)
    factors = tuple(dM.domain.to_sympy(f) for f in _invf(dM))
    # The deprecated RawMatrix over a polynomial ring gives Polys.
    if hasattr(m, "ring") and m.ring.is_PolynomialRing:
        K = m.ring
        factors = tuple(Poly(f, K.symbols, domain=K.domain) for f in factors)
    return factors


# Shared-table operations (scaffolded by just/native/new_op.py).
hermite_normal_form = _r._native_function("hermite_normal_form", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
smith_normal_form = _r._native_function("smith_normal_form", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
smith_normal_decomp = _r._native_function("smith_normal_decomp", _sys.modules[__name__])
