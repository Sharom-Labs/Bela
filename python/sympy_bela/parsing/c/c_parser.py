"""The unavailable-backend branch of SymPy's optional C parser."""


class CCodeConverter:
    """C-to-expression conversion requires the deferred Clang backend."""

    def __init__(self, *args, **kwargs):
        raise ImportError("Module not Installed")
