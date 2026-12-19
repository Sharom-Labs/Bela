"""The unavailable-backend branch of SymPy's optional Fortran parser."""


class ASR2PyVisitor:
    """Fortran-to-expression conversion requires the deferred LFortran backend."""

    def __init__(self, *args, **kwargs):
        raise ImportError("lfortran not available")
