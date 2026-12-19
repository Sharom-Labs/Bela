"""Native free-index conformance and contraction analysis."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela import (
    IndexConformanceException,
)
from sympy_bela._sympy_bela import (
    _get_contraction_structure as get_contraction_structure,
)

get_indices = _r._native_function("index_methods.get_indices", sys.modules[__name__])

__all__ = ["IndexConformanceException", "get_contraction_structure", "get_indices"]

IndexConformanceException.__module__ = __name__
