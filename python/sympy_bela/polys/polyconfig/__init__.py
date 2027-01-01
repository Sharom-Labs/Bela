"""The configuration of the polynomial algorithms
(``sympy.polys.polyconfig``); it lives in Rust
(``sympy_bela._sympy_bela.polys.polyconfig``)."""

from contextlib import contextmanager

from sympy_bela._sympy_bela.polys.polyconfig import *
from sympy_bela._sympy_bela.polys.polyconfig import _Using


@contextmanager
def using(**kwargs):
    """Set the configuration items ``kwargs`` for the ``with`` block."""
    with _Using(**kwargs):
        yield
