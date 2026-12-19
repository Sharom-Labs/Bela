"""LaTeX parsing, as ``sympy.parsing.latex``.

SymPy parses LaTeX with an ANTLR grammar or a Lark grammar, each needing its
optional runtime package; without it ``parse_latex`` raises SymPy's
``ImportError``. bela implements the Lark backend.
"""

from sympy_bela import _sympy_bela as _r

from .errors import LaTeXParsingError
from .lark import LarkLaTeXParser, TransformToSymPyExpr, parse_latex_lark

__all__ = [
    "LaTeXParsingError",
    "LarkLaTeXParser",
    "TransformToSymPyExpr",
    "check_matrix_delimiters",
    "parse_latex",
    "parse_latex_lark",
]


def check_matrix_delimiters(latex_str):
    _r._latex_check_matrix_delimiters(latex_str)


def parse_latex(s, strict=False, backend="antlr"):
    return _r._latex_parse(s, strict, backend)
