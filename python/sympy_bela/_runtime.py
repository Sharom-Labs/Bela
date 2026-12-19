"""Private general object bridge and shared runtime codec probes."""

import sys

from sympy_bela import _sympy_bela


def _install_private(module):
    """Install table-owned private builtins with stable pickleable names."""
    prefix = module.__name__ + "."
    for name, home, _signature in _sympy_bela._native_ops():
        # Instance protocols are installed on their receiver class, not as
        # free functions in this module.
        if home.startswith(prefix) and not home.startswith(prefix + "instance_protocol."):
            function = _sympy_bela._native_function(name, module)
            setattr(module, name, function)
            short = home.rsplit(".", 1)[-1]
            if not hasattr(module, short):
                setattr(module, short, function)


def _call_expanded(function, prefix, args, kwargs):
    """Runtime call syntax: retain mapping/iterator protocols and result identity.

    This implements only the interpreter's call operator, not an operation's
    binding or a class kernel. Native callers expand via the shared kernel.
    """
    if not prefix:
        # A single star uses CALL_FUNCTION_EX's qualified non-iterable error;
        # adding even an empty preceding star changes CPython's diagnostic.
        return function(*args, **kwargs)
    return function(*prefix, *args, **kwargs)


_install_private(sys.modules[__name__])
