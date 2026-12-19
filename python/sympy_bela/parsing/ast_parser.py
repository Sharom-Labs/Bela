"""Parse Python expressions through ``ast``, as ``sympy.parsing.ast_parser``."""

from sympy_bela import _sympy_bela as _r

__all__ = ["parse_expr"]


def parse_expr(s, local_dict):
    return _r._ast_parse_expr(s, local_dict)
