"""Publish the engine's independent-call descriptors on the package."""

from sympy_bela._sympy_bela import _native_function


def function(module, name):
    return _native_function(name, module)
