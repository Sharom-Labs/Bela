"""Options of ``Poly`` and the polynomial functions
(``sympy.polys.polyoptions``). The option objects and the processing run
in Rust (``sympy_bela._sympy_bela.polys.polyoptions``); ``Options`` is the ``dict``
shell over them."""

from sympy_bela._sympy_bela.polys import polyoptions as _native
from sympy_bela._sympy_bela.polys.polyoptions import *

__all__ = ["Options"]


class Options(dict):
    """``Options(gens, args, flags=None, strict=False)``: the processed
    options, with each option's value (or default) as an attribute."""

    def __init__(self, gens, args, flags=None, strict=False):
        _native._options_init(self, gens, args, flags, strict)

    def __getattr__(self, name):
        return _native._options_get(self, name)

    def __setattr__(self, name, value):
        if _native._is_option(name):
            self[name] = value
        else:
            super().__setattr__(name, value)

    args = property(lambda self: _native._options_view(self, 0))
    options = property(lambda self: _native._options_view(self, 1))
    flags = property(lambda self: _native._options_view(self, 2))


def _option(name):
    """The property reading option ``name`` (or its default)."""
    return property(lambda self: _native._options_get(self, name))


for _name in _native._names:
    setattr(Options, _name, _option(_name))
del _name


def build_options(gens, args=None):
    """Options from ``gens`` and ``args``, or ``args['opt']`` as given."""
    return _native.build_options(gens, args)

# Shared-table operations (scaffolded by just/native/new_op.py).
from sympy_bela import _sympy_bela as _r

_r._native_install(Options, "Options")
