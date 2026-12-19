"""SymPy's ``sympy.functions.special.singularity_functions``:
``SingularityFunction``, a built-in bela function (``eval``, ``fdiff``,
the rewrites and series are in Rust,
``bela_special::singularity``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.functions.special._glue import _SpecialFunction

__all__ = ["SingularityFunction"]


class SingularityFunction(_SpecialFunction):
    """Macaulay's bracket ``<x - a>**n``."""

    __slots__ = ()
    is_real = True
    _index_args = (2, 3)


_r._register_more({"SingularityFunction": SingularityFunction})
