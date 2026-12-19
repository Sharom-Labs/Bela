"""SymPy's ``print_gtk``: MathML shown in GtkMathView."""

__all__ = ["print_gtk"]


def print_gtk(x, start_viewer=True):
    """Print to Gtkmathview, a gtk widget capable of rendering MathML.

    SymPy converts the content MathML of ``mathml(x)`` to presentation
    MathML with the XSLT stylesheets of ``sympy.utilities.mathml``, which
    bela doesn't have."""
    raise NotImplementedError(
        "print_gtk needs sympy.utilities.mathml's c2p, which bela doesn't have"
    )
