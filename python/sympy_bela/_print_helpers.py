"""The ``Printable`` mixin (SymPy's ``core._print_helpers``)."""


class Printable:
    """Mixin giving a class SymPy's default str, repr and LaTeX display.

    ``init_printing`` swaps ``_repr_png_``, ``_repr_svg_`` and
    ``_repr_latex_`` to choose what Jupyter shows.
    """

    __slots__ = ()

    # Always the default (lex) ordering, regardless of global settings.
    def __str__(self):
        from sympy_bela.printing.str import sstr

        return sstr(self, order=None)

    __repr__ = __str__

    def _repr_disabled(self):
        """No-op repr so IPython falls back to another representation."""
        return

    _repr_png_ = _repr_disabled
    _repr_svg_ = _repr_disabled

    def _repr_latex_(self):
        """LaTeX representation for IPython's text/latex display."""
        from sympy_bela.printing.latex import latex

        s = latex(self, mode="plain")
        return f"$\\displaystyle {s}$"
