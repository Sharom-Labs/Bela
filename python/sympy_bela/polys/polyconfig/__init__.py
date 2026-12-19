"""The configuration of the polynomial algorithms
(``sympy.polys.polyconfig``); it lives in Rust
(``sympy_bela._sympy_bela.polys.polyconfig``)."""

from contextlib import contextmanager

from sympy_bela._sympy_bela.polys.polyconfig import *
from sympy_bela._sympy_bela.polys.polyconfig import _Using


@contextmanager
def using(**kwargs):
    """Set the configuration items ``kwargs`` for the ``with`` block."""
    # As SymPy's: the items are reset after the block, but not when it
    # raises (nor when the generator is closed early).
    items = _Using(**kwargs)
    items.__enter__()
    yield
    items.__exit__(None, None, None)
