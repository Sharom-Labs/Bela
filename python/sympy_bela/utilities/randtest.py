"""SymPy's deprecated ``sympy.utilities.randtest``: importing it warns; its
names are ``sympy.core.random``'s, re-exported (``sympy_bela._reexports``)."""

from sympy_bela.utilities.exceptions import sympy_deprecation_warning

sympy_deprecation_warning(
    "The sympy.utilities.randtest submodule is deprecated. Use sympy.core.random instead.",
    deprecated_since_version="1.6",
    active_deprecations_target="deprecated-sympy-utilities-submodules",
)
