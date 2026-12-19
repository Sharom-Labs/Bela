"""SymPy's ``sympy.simplify.cse_opts``: the pre- and post-processing of
``cse`` that write sums with an extractable minus sign as ``-1*(-sum)``
and back (Rust)."""

import sys as _native_sys

import sympy_bela._sympy_bela as _native_r

sub_pre = _native_r._native_function("sub_pre", _native_sys.modules[__name__])
sub_post = _native_r._native_function("sub_post", _native_sys.modules[__name__])
