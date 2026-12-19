"""SymPy's deprecated ``sympy.core.compatibility``: importing it warns; it
re-exports a few helpers from where they live now."""

from sympy_bela.utilities.exceptions import sympy_deprecation_warning

sympy_deprecation_warning(
    """
The sympy.core.compatibility submodule is deprecated.

This module was only ever intended for internal use. Some of the functions
that were in this module are available from the top-level SymPy namespace,
i.e.,

    from sympy import ordered, default_sort_key

The remaining were only intended for internal SymPy use and should not be used
by user code.
""",
    deprecated_since_version="1.10",
    active_deprecations_target="deprecated-sympy-core-compatibility",
)

from sympy_bela.core.sorting import _nodes, default_sort_key, ordered  # noqa: F401
from sympy_bela.utilities.iterables import NotIterable, iterable  # noqa: F401
from sympy_bela.utilities.misc import as_int as _as_int  # noqa: F401
