"""SymPy's ``sympy.simplify.cse_main``: common subexpression elimination
(``cse``) and its pre- and postprocessing idioms, in Rust."""

from sympy_bela._sympy_bela.simplify.cse_main import *
from sympy_bela._sympy_bela.simplify.cse_main import __all__ as _all
from sympy_bela.core.exprtools import factor_terms as _factor_terms
from sympy_bela.simplify.cse_opts import sub_post as _sub_post
from sympy_bela.simplify.cse_opts import sub_pre as _sub_pre
from sympy_bela.utilities.iterables import numbered_symbols  # noqa: F401 - one object, as SymPy's

# SymPy's ``optimizations='basic'`` (``cse`` takes the string natively).
basic_optimizations = [(_sub_pre, _sub_post), (_factor_terms, None)]

__all__ = list(_all)


from collections import defaultdict  # noqa: F401 - live native constructor binding

import sympy_bela._sympy_bela as _native
from sympy_bela import _runtime
from sympy_bela.core.containers import OrderedSet  # noqa: F401 - live native constructor binding


class FuncArgTracker:
    """Live value numbering with ordered forward and inverse argument maps."""


_native._native_install(FuncArgTracker, "FuncArgTracker")
__all__.append("FuncArgTracker")


class Unevaluated:
    @property
    def free_symbols(self):
        return _runtime.obj_property(
            self, "sympy.simplify.cse_main.Unevaluated", "free_symbols"
        )


_native._native_install(Unevaluated, "Unevaluated")
Unevaluated.__repr__ = Unevaluated.__str__
