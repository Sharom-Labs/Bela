"""SymPy's ``sympy.polys.numberfields.exceptions``."""

__all__ = ["ClosureFailure", "MissingUnityError", "StructureError"]


class ClosureFailure(Exception):
    """An element of a module could not be represented in a submodule."""


class StructureError(Exception):
    """A computation needs a structure (e.g. a ring) that is missing."""


class MissingUnityError(StructureError):
    """A module that should contain unity doesn't."""
