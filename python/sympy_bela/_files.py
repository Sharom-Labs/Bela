"""Expressions as files that every later version of bela can read.

The operations are in ``crates/bela-native-misc/src/ops/files.rs``, and the
format is described in ``docs/file-format.md``.
"""

import sys as _sys

import sympy_bela._sympy_bela as _r

to_bytes = _r._native_function("to_bytes", _sys.modules[__name__])
from_bytes = _r._native_function("from_bytes", _sys.modules[__name__])
