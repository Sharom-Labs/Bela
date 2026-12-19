"""SymPy's ``sympy.simplify.traversaltools``: the deprecated home of
``use`` (now ``sympy.use``)."""

from sympy_bela.core.traversal import _moved
from sympy_bela.core.traversal import use as _use

use = _moved(
    _use,
    "sympy.simplify.traversaltools",
    "the top-level sympy namespace, like\n\n        sympy.use",
)
