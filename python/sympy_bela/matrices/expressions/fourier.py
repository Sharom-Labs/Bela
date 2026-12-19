"""``DFT`` and ``IDFT``, the unitary discrete Fourier transform matrices
(``sympy.matrices.expressions.fourier``); the entries and inverses are in
Rust (``bela_matrices::expressions::fourier``)."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core.sympify import _sympify
from sympy_bela.matrices.expressions.matexpr import MatrixExpr

__all__ = ["DFT", "IDFT"]


class DFT(MatrixExpr):
    """``DFT(n)``: the ``n x n`` matrix of ``w**(i*j)/sqrt(n)``,
    ``w = exp(-2*pi*I/n)``."""

    __slots__ = ()

    def __new__(cls, n):
        return _r._mat_new(cls.__name__, [_sympify(n)])

    @property
    def n(self):
        return self.args[0]


class IDFT(DFT):
    """``IDFT(n)``: the inverse of ``DFT(n)``."""

    __slots__ = ()


_r._register_more({"DFT": DFT, "IDFT": IDFT})
