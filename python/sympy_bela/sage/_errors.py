"""The errors of this module."""


class ConversionError(NotImplementedError):
    """An object has no faithful counterpart in the other system."""


class NotAVariable(TypeError, ValueError):
    """Something else was given where a variable has to be.

    SageMath raises a `TypeError` in some functions and a `ValueError` in
    others.
    """
