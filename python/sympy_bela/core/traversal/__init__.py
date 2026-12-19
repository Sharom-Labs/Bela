"""SymPy's ``sympy.core.traversal``: walking expression trees, in Rust
(``sympy_bela._sympy_bela.core.traversal``)."""

from __future__ import annotations

import functools

from sympy_bela._sympy_bela.core.traversal import (  # noqa: F401
    _Walk,
    bottom_up,
    iterargs,
    iterfreeargs,
    postorder_traversal,
    preorder_traversal,
    use,
)


def walk(e, *target):
    """Iterate through the args that are the given types (target) and
    return a list of the args that were traversed; arguments
    that are not of the specified types are not traversed."""
    return _Walk(e, *target)


def _moved(func, module, where):
    """``func`` warning that using it from ``module`` is deprecated (SymPy
    1.10, "deprecated-traversal-functions-moved")."""
    name = func.__name__

    def wrapper(*args, **kwargs):
        from sympy_bela.utilities.exceptions import sympy_deprecation_warning

        sympy_deprecation_warning(
            f"""
    Using {name} from the {module} submodule is
    deprecated.

    Instead, use {name} from {where}
    """,
            deprecated_since_version="1.10",
            active_deprecations_target="deprecated-traversal-functions-moved",
        )
        return func(*args, **kwargs)

    # As SymPy's ``deprecated`` decorator: ``functools.wraps``, so the
    # signature is ``func``'s.
    return functools.wraps(func)(wrapper)


# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.sorting")
