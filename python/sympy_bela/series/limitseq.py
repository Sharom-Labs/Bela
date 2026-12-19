"""SymPy's ``sympy.series.limitseq``: ``difference_delta`` and
``limit_seq``, computed in Rust."""

import sys as _native_sys

import sympy_bela._sympy_bela as _native_r

__all__ = ["difference_delta", "limit_seq"]

difference_delta = _native_r._native_function(
    "difference_delta", _native_sys.modules[__name__]
)
limit_seq = _native_r._native_function("limit_seq", _native_sys.modules[__name__])
dominant = _native_r._native_function("dominant", _native_sys.modules[__name__])
