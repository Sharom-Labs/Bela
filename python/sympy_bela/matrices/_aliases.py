"""The older names of ``MatrixBase`` methods that SymPy keeps (and the
elementwise calculus methods), each a call of the method it names."""

from __future__ import annotations

from sympy_bela.core.symbol import Dummy

_lambda = Dummy("lambda")


class _MatrixAliases:
    """Mixed into ``MatrixBase``."""

    __slots__ = ()

    def berkowitz_eigenvals(self, **flags):
        """``eigenvals(**flags)``."""
        return self.eigenvals(**flags)

    def jordan_cell(self, eigenval, n):
        """``jordan_block(size=n, eigenvalue=eigenval)``."""
        return self.jordan_block(size=n, eigenvalue=eigenval)

    def jordan_cells(self, calc_transformation=True):
        """``P, J.get_diag_blocks()`` for ``P, J = jordan_form()``."""
        P, J = self.jordan_form()
        return P, J.get_diag_blocks()

    def permuteBkwd(self, perm):
        """Permute the rows with ``perm`` in reverse."""
        return self.permute_rows(perm, direction="backward")

    def permuteFwd(self, perm):
        """Permute the rows with ``perm``."""
        return self.permute_rows(perm, direction="forward")
