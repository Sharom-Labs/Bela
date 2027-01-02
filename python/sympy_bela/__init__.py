"""sympy-Bela, a SymPy-compatible mathematics backend."""

from sympy_bela import _naming

_naming.install()

# isort: split
from sympy_bela import core

# isort: split
from sympy_bela import _deferred
from sympy_bela._files import from_bytes as from_bytes
from sympy_bela._files import to_bytes as to_bytes
from sympy_bela._numeric import LambdifyFallbackWarning as LambdifyFallbackWarning
from sympy_bela._sympy_alias import install_as_sympy as install_as_sympy
from sympy_bela._sympy_bela import __version__ as __version__

__all__ = [
    "LambdifyFallbackWarning",
    "diff_many",
    "dsolve_many",
    "expand_many",
    "factor_many",
    "from_bytes",
    "install_as_sympy",
    "integrate_many",
    "limit_many",
    "owens_t",
    "series_many",
    "set_num_threads",
    "simplify_many",
    "solve_many",
    "summation_many",
    "sympy",
    "to_bytes",
]

if not _deferred.defer(globals()):
    # The dialect registers its classes and shared services as it loads.
    import sys as _sys
    from importlib import import_module as _import_module

    from sympy_bela._batch import function as _batch_function
    from sympy_bela._parallel import set_num_threads as set_num_threads
    from sympy_bela.functions.special.error_functions import owens_t as owens_t

    sympy = _import_module("sympy_bela.sympy")
    for _name in __all__:
        if _name.endswith("_many"):
            globals()[_name] = _batch_function(_sys.modules[__name__], _name)
