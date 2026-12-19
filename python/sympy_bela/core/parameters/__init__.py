"""SymPy's ``sympy.core.parameters``: the per-thread global parameters,
which live in the engine."""

from contextlib import contextmanager

import sympy_bela._sympy_bela as _r

__all__ = ["_exp_is_pow", "distribute", "evaluate", "global_parameters"]


class evaluate:
    """Control automatic evaluation, as SymPy's ``evaluate``::

        with evaluate(False):
            x + x  # Add(x, x), not 2*x

    The setting is per thread. Operators and the constructors of ``Add``,
    ``Mul``, ``Pow`` and functions follow it.
    """

    def __init__(self, x: bool):
        self.x = bool(x)
        self.old: list[bool] = []

    def __enter__(self):
        self.old.append(_r._get_evaluate())
        _r._set_evaluate(self.x)

    def __exit__(self, exc_type, exc_val, exc_tb):
        _r._set_evaluate(self.old.pop())


_FLAGS = {
    "evaluate": (_r._get_evaluate, _r._set_evaluate),
    "distribute": (_r._get_distribute, _r._set_distribute),
    "exp_is_pow": (_r._get_exp_is_pow, _r._set_exp_is_pow),
}


class _global_parameters:
    """``global_parameters``: ``evaluate``, ``distribute`` and
    ``exp_is_pow``, per thread."""

    __slots__ = ()

    def __getattr__(self, name):
        if name in _FLAGS:
            return _FLAGS[name][0]()
        raise AttributeError(name)

    def __setattr__(self, name, value):
        if name not in _FLAGS:
            raise AttributeError(name)
        _FLAGS[name][1](bool(value))


global_parameters = _global_parameters()


@contextmanager
def _flag(name, x):
    get, put = _FLAGS[name]
    old = get()
    try:
        put(bool(x))
        yield
    finally:
        put(old)


def distribute(x):
    """Control whether a number is distributed over a sum
    (``2*(x + 1)``)."""
    return _flag("distribute", x)


def _exp_is_pow(x):
    """Control whether ``exp(x)`` is ``Pow(E, x)``."""
    return _flag("exp_is_pow", x)


# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.singleton")
