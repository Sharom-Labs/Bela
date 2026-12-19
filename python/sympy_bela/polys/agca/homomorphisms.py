"""SymPy's ``sympy.polys.agca.homomorphisms``; Rust
(``sympy_bela._sympy_bela.polys.agca``)."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.polys.agca.modules import (  # noqa: F401 - live source globals
    FreeModule,
    Module,
    QuotientModule,
    SubModule,
    SubQuotientModule,
)
from sympy_bela.polys.polyerrors import CoercionFailed  # noqa: F401 - live source exception


class ModuleHomomorphism:
    """A module homomorphism with ordinary mutable source fields."""

    __hash__ = None


class MatrixHomomorphism(ModuleHomomorphism):
    """A module map represented by its tuple of generator images."""


class FreeModuleHomomorphism(MatrixHomomorphism):
    """A map whose domain is free or a quotient of a free module."""


class SubModuleHomomorphism(MatrixHomomorphism):
    """A map whose domain is a submodule or subquotient."""


for _class in (
    ModuleHomomorphism,
    MatrixHomomorphism,
    FreeModuleHomomorphism,
    SubModuleHomomorphism,
):
    _r._native_install(_class, _class.__name__)
del _class


homomorphism = _r._native_function("homomorphism", _sys.modules[__name__])

__all__ = [
    "FreeModuleHomomorphism",
    "MatrixHomomorphism",
    "ModuleHomomorphism",
    "SubModuleHomomorphism",
    "homomorphism",
]
