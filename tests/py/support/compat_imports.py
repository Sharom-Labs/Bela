"""Resolve the existing backend IDs in SymPy compatibility comparisons."""

from importlib import import_module


def import_compat(backend):
    """Keep the stable backend ID separate from its public import path."""
    return import_module("sympy_bela.sympy" if backend == "sympy_bela" else backend)
