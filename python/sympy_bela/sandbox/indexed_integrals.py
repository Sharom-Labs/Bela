"""``IndexedIntegral`` (``sympy.sandbox.indexed_integrals``): an
``Integral`` over ``Indexed`` variables, each replaced by a ``Dummy``
(``_indexed_process_limits`` is in Rust, ``bela_integrals``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core import sympify
from sympy_bela.core.expr import Expr
from sympy_bela.integrals.integrals import Integral

__all__ = ["IndexedIntegral"]


class IndexedIntegral(Integral):
    """
    Experimental class to test integration by indexed variables.

    Usage is analogue to ``Integral``, it simply adds awareness of
    integration over indices.

    Contraction of non-identical index symbols referring to the same
    ``IndexedBase`` is not yet supported.
    """

    def __new__(cls, function, *limits, **assumptions):
        repl, limits = _r._indexed_process_limits(limits)
        function = sympify(function).xreplace(repl)
        integral = Integral(function, *limits, **assumptions)
        obj = Expr.__new__(cls, *integral.args)
        obj._indexed_repl = repl
        obj._indexed_reverse_repl = {val: key for key, val in repl.items()}
        return obj

    def _integral(self):
        """The native ``Integral`` with these arguments."""
        return Integral(*self.args)

    def _sympystr(self, printer):
        return printer._print(self._integral())

    def doit(self):
        return self._integral().doit().xreplace(self._indexed_reverse_repl)
