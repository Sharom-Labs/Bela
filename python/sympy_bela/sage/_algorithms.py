"""Switch `algorithm="bela"` on and off.

SageMath has a table of integration algorithms. `limit`, `sum`, and `solve`
have none, so the code of these functions is replaced while the module is on.
The function objects stay the same: a name that a session or a script holds
already, or a copy that is made meanwhile, follows both changes.
"""

import inspect
import sys
import threading
from importlib import metadata
from types import FunctionType

from sage.calculus.calculus import limit, symbolic_sum
from sage.symbolic.integration.integral import available_integrators
from sage.symbolic.relation import solve

from sympy_bela.sage import _operations, _solve

NAME = "bela"


def _forward(*args, **kwds):
    # Runs with the global names of a module of SageMath, so it can use only
    # what it imports itself.
    from sympy_bela.sage._algorithms import _dispatch

    return _dispatch("FUNCTION", args, kwds)


class _Extended:
    """A function of SageMath that takes one more algorithm."""

    def __init__(self, function, implementation):
        self.function = function
        self.implementation = implementation
        self.code = function.__code__
        self.original = FunctionType(
            self.code,
            function.__globals__,
            function.__name__,
            function.__defaults__,
            function.__closure__,
        )
        self.original.__kwdefaults__ = function.__kwdefaults__
        self.original.__doc__ = function.__doc__
        self.original.__module__ = function.__module__
        self.signature = inspect.signature(self.original)
        constants = tuple(
            function.__name__ if c == "FUNCTION" else c
            for c in _forward.__code__.co_consts
        )
        self.forward = _forward.__code__.replace(
            co_consts=constants, co_name=self.code.co_name
        )

    def install(self):
        self.function.__code__ = self.forward
        # `inspect.signature` and the help of SageMath look here.
        self.function.__wrapped__ = self.original

    def remove(self):
        self.function.__code__ = self.code
        self.function.__dict__.pop("__wrapped__", None)

    def __call__(self, args, kwds):
        if "algorithm" in kwds:
            chosen = kwds["algorithm"]
            chosen = isinstance(chosen, str) and chosen == NAME
        else:
            chosen = any(type(a) is str and a == NAME for a in args) and (
                self.signature.bind(*args, **kwds).arguments.get("algorithm") == NAME
            )
        return (self.implementation if chosen else self.original)(*args, **kwds)


_FUNCTIONS = {
    function.__name__: _Extended(function, implementation)
    for function, implementation in (
        (limit, _operations.limit),
        (symbolic_sum, _operations.symbolic_sum),
        (solve, _solve.solve),
    )
}
_LOCK = threading.Lock()


def _dispatch(name, args, kwds):
    return _FUNCTIONS[name](args, kwds)


def is_enabled():
    """Whether `algorithm="bela"` can be used."""
    return available_integrators.get(NAME) is _operations.integrate


def enable():
    """Add `algorithm="bela"` to `integrate`, `limit`, `solve`, and `sum`.

    Calls without it give the same results as before. Returns `algorithm_libraries()`.
    """
    with _LOCK:
        if not is_enabled():
            if NAME in available_integrators:
                raise RuntimeError(
                    "SageMath has another integration algorithm with the name bela"
                )
            available_integrators[NAME] = _operations.integrate
            for extended in _FUNCTIONS.values():
                extended.install()
    return algorithm_libraries()


def disable():
    """Take `algorithm="bela"` away again."""
    with _LOCK:
        if is_enabled():
            for extended in _FUNCTIONS.values():
                extended.remove()
            del available_integrators[NAME]


def algorithm_libraries():
    """The library that answers for `algorithm="sympy"` and for `"bela"`."""
    from sympy_bela import __version__

    bela = f"Bela {__version__}"
    if _bela_is_sympy():
        return {"sympy": bela, "bela": bela}
    try:
        sympy = f"SymPy {metadata.version('sympy')}"
    except metadata.PackageNotFoundError:
        sympy = "not installed"
    return {"sympy": sympy, "bela": bela}


def _bela_is_sympy():
    """Whether `import sympy` gives Bela, found out without importing it."""
    module = sys.modules.get("sympy")
    if module is not None:
        return module.__name__.startswith("sympy_bela") or hasattr(module, "__bela__")
    return any(
        type(finder).__module__ in ("sympy_bela._sympy_alias", "_sympy_bela_startup")
        for finder in sys.meta_path
    )
