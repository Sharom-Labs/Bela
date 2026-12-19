"""SymPy's ``sympy.plotting.backends.textbackend.text``."""

from functools import partialmethod as _m

from sympy_bela._sympy_bela.plotting import backends as _b
from sympy_bela.plotting.backends import base_backend

__all__ = ["TextBackend"]


class TextBackend(base_backend.Plot):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)

    show = _m(_b._text_show)

    def close(self):
        pass
