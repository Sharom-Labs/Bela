"""Shared error-propagation operations."""

import sys

import sympy_bela._sympy_bela as _r

variance_prop = _r._native_function("variance_prop", sys.modules[__name__])
