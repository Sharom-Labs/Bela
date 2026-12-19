"""SymPy's ``sympy.utilities.source``: look up a callable by dotted name
(Python plumbing)."""

import importlib as _importlib
import sys as _sys

import sympy_bela._sympy_bela as _r


def get_class(lookup_view):
    """The callable named by the dotted path ``lookup_view`` (anything
    else is returned as it is)."""
    if isinstance(lookup_view, str):
        mod_name, func_name = get_mod_func(lookup_view)
        if func_name != "":
            lookup_view = getattr(_importlib.import_module(mod_name), func_name)
            if not callable(lookup_view):
                raise AttributeError(f"'{mod_name}.{func_name}' is not a callable.")
    return lookup_view


get_mod_func = _r._native_function("get_mod_func", _sys.modules[__name__])
