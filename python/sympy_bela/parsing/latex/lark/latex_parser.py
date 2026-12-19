"""The Lark LaTeX parser, as ``sympy.parsing.latex.lark.latex_parser``."""

from sympy_bela import _sympy_bela as _r

from .transformer import TransformToSymPyExpr

__all__ = ["LarkLaTeXParser", "TransformToSymPyExpr", "parse_latex_lark"]


class LarkLaTeXParser:
    r"""Class for converting input `\mathrm{\LaTeX}` strings into SymPy
    Expressions, with Lark running ``grammar/latex.lark`` (or
    ``grammar_file``) and ``transformer`` (default
    :py:class:`TransformToSymPyExpr`) building the expression."""

    def __init__(
        self,
        print_debug_output=False,
        transform=True,
        grammar_file=None,
        transformer=None,
    ):
        _r._latex_lark_parser_init(
            self, print_debug_output, transform, grammar_file, transformer
        )

    def doparse(self, s: str):
        return _r._latex_lark_doparse(self, s)


def parse_latex_lark(s: str):
    """Experimental LaTeX parser using Lark."""
    return _r._latex_parse_lark(s)
