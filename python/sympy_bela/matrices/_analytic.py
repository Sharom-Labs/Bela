"""The ``MatrixBase`` methods built on eigenvalues and Jordan forms (``exp``,
``log``, ``analytic_func``, the powers by Jordan blocks, recursion and
Cayley-Hamilton, ``singular_values``, ``norm``, ``condition_number``), and
the elementwise ``simplify``/``refine``, ``orthogonalize``, ``dual`` and
``D``. The computations are in Rust (``bela_matrix::analytic``,
``vectors``); these methods convert the arguments and results.

The glue follows SymPy 1.14's ``sympy/matrices/matrixbase.py``, Copyright
(c) SymPy Development Team, BSD-3-Clause.
"""

from __future__ import annotations

from sympy_bela import _sympy_bela as _r
from sympy_bela.core import sympify


class _MatrixAnalytic:
    """Mixed into ``MatrixBase``."""

    __slots__ = ()

    # -- functions of a matrix -------------------------------------------------

    def _eval_matrix_exp_jblock(self):
        """The exponential of a Jordan block."""
        return self._fromrs(_r._mat_unary("exp_jblock", self._rs()))

    def _eval_matrix_log_jblock(self):
        """The logarithm of a Jordan block."""
        return self._fromrs(_r._mat_unary("log_jblock", self._rs()))

    def _matrix_pow_by_jordan_blocks(self, num):
        return self._fromrs(_r._mat_pow_by("jordan", self._rs(), sympify(num)))

    def _eval_pow_by_recursion(self, num):
        return self._fromrs(_r._mat_pow_by("recursion", self._rs(), sympify(num)))

    def _eval_pow_by_cayley(self, exp):
        return self._fromrs(_r._mat_pow_by("cayley", self._rs(), sympify(exp)))

    # -- singular values and norms ---------------------------------------------

    # -- Householder reductions and the SVD ------------------------------------

    # -- vectors and tensors ---------------------------------------------------

    @property
    def D(self):
        """The Dirac conjugate ``M.H*mgamma(0)`` of a 4-row matrix."""
        if self.rows != 4:
            raise AttributeError
        from sympy_bela.matrices.dense import diag

        return self.H * diag(1, 1, -1, -1)
