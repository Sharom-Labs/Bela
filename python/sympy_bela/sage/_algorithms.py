"""Switch `algorithm="bela"` on and off.

SageMath has a table of integration algorithms. The other functions have none,
so their code is replaced while the module is on. The function objects stay the
same: a name that a session or a script holds already, or a copy that is made
meanwhile, follows both changes.

The methods of expressions call these functions, except `simplify`, which is
compiled. Its entry in the class of expressions is replaced.
"""

import ctypes
import functools
import gc
import inspect
import sys
import threading
from importlib import metadata
from types import FunctionType

from sage.calculus.calculus import (
    inverse_laplace,
    laplace,
    limit,
    symbolic_product,
    symbolic_sum,
)
from sage.calculus.functional import simplify
from sage.symbolic.expression import Expression
from sage.symbolic.integration.integral import available_integrators
from sage.symbolic.relation import solve

from sympy_bela.sage import _operations, _simplification, _solve, _transforms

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
        chosen = _chosen(self.signature, args, kwds)
        return (self.implementation if chosen else self.original)(*args, **kwds)


def _chosen(signature, args, kwds):
    """Whether a call names Bela as its algorithm."""
    if "algorithm" in kwds:
        algorithm = kwds["algorithm"]
        return isinstance(algorithm, str) and algorithm == NAME
    return any(type(a) is str and a == NAME for a in args) and (
        signature.bind(*args, **kwds).arguments.get("algorithm") == NAME
    )


class _ExtendedMethod:
    """A compiled method of SageMath that takes one more algorithm.

    Its class is compiled, too, and refuses new attributes. So the table of
    its attributes is changed, and Python is told about that.
    """

    def __init__(self, owner, name, implementation):
        self.owner, self.name = owner, name
        self.original = original = vars(owner)[name]
        signature = inspect.signature(original)

        @functools.wraps(original)
        def method(*args, **kwds):
            chosen = _chosen(signature, args, kwds)
            return (implementation if chosen else original)(*args, **kwds)

        self.method = method

    def _set(self, method):
        [table] = gc.get_referents(vars(self.owner))
        table[self.name] = method
        ctypes.pythonapi.PyType_Modified(ctypes.py_object(self.owner))

    def install(self):
        self._set(self.method)

    def remove(self):
        self._set(self.original)


_FUNCTIONS = {
    function.__name__: _Extended(function, implementation)
    for function, implementation in (
        (limit, _operations.limit),
        (symbolic_sum, _operations.symbolic_sum),
        (symbolic_product, _operations.symbolic_product),
        (solve, _solve.solve),
        (laplace, _transforms.laplace),
        (inverse_laplace, _transforms.inverse_laplace),
        (simplify, _simplification.simplify),
    )
}
_EXTENDED = (
    _ExtendedMethod(Expression, "simplify", _simplification.simplify_expression),
    *_FUNCTIONS.values(),
)
_LOCK = threading.Lock()


def _dispatch(name, args, kwds):
    return _FUNCTIONS[name](args, kwds)


def is_enabled():
    """Whether `algorithm="bela"` can be used."""
    return available_integrators.get(NAME) is _operations.integrate


def enable():
    """Add `algorithm="bela"` wherever SageMath has `algorithm="sympy"`.

    These are `integrate`, `limit`, `sum`, `product`, `solve`, `laplace`,
    `inverse_laplace`, and `simplify`. Calls without it give the same results
    as before. Returns `algorithm_libraries()`.
    """
    with _LOCK:
        if not is_enabled():
            if NAME in available_integrators:
                raise RuntimeError(
                    "SageMath has another integration algorithm with the name bela"
                )
            for extended in _EXTENDED:
                extended.install()
            available_integrators[NAME] = _operations.integrate
    return algorithm_libraries()


def disable():
    """Take `algorithm="bela"` away again."""
    with _LOCK:
        if is_enabled():
            for extended in _EXTENDED:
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
