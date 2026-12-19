"""Mathematica syntax, as ``sympy.parsing.mathematica``."""

from typing import ClassVar

from sympy_bela import _sympy_bela as _r

__all__ = [
    "MathematicaParser",
    "mathematica",
    "named_characters_to_unicode",
    "parse_mathematica",
    "parse_mathematica_to_fullformlist",
]


def mathematica(s, additional_translations=None):
    from sympy_bela.core.sympify import sympify
    from sympy_bela.utilities.exceptions import sympy_deprecation_warning

    sympy_deprecation_warning(
        """The ``mathematica`` function for the Mathematica parser is now
deprecated. Use ``parse_mathematica`` instead.
The parameter ``additional_translation`` can be replaced by SymPy's
.replace( ) or .subs( ) methods on the output expression instead.""",
        deprecated_since_version="1.11",
        active_deprecations_target="mathematica-parser-new",
    )
    parser = MathematicaParser(additional_translations)
    return sympify(parser._parse_old(s))


def parse_mathematica(s):
    return _r._mma_parse(s)


def parse_mathematica_to_fullformlist(s):
    return _r._mma_source_fullform(s)


def named_characters_to_unicode(s):
    return _r._mma_named_characters(s)


class MathematicaParser:
    INFIX = "Infix"
    PREFIX = "Prefix"
    POSTFIX = "Postfix"
    FLAT = "Flat"
    RIGHT = "Right"
    LEFT = "Left"

    _literal = _r._mma_literal_pattern()

    TRANSLATIONS = _r._mma_class_translations()
    cache_original: ClassVar[dict] = {}
    cache_compiled: ClassVar[dict] = {}

    def __init__(self, additional_translations=None):
        _r._mma_init(self, additional_translations)

    @classmethod
    def _compile_dictionary(cls, dic):
        return _r._mma_compile_dictionary(dic)

    def _parse_old(self, s):
        return _r._mma_parse_old(self.translations, s)

    def parse(self, s):
        return _r._mma_parse(s)

    def parse_fullformlist(self, s):
        return _r._mma_source_fullform(s)

    def _from_mathematica_to_tokens(self, code):
        return _r._mma_tokens(code)

    def _from_tokens_to_fullformlist(self, tokens):
        return _r._mma_fullformlist(tokens)

    def _parse_after_braces(self, tokens, inside_enclosure=False):
        return _r._mma_parse_after_braces(tokens, inside_enclosure)

    def _is_op(self, token):
        return _r._mma_is_op(token)

    @classmethod
    def _get_neg(cls, x):
        return _r._mma_get_neg(x)

    @classmethod
    def _get_inv(cls, x):
        return _r._mma_get_inv(x)

    def _from_fullform_to_fullformlist(self, wmexpr):
        return _r._mma_fullform_to_list(wmexpr)

    def _from_fullformlist_to_fullformsympy(self, pylist):
        return _r._mma_list_to_fullformsympy(pylist)

    def _from_fullformsympy_to_sympy(self, mform):
        return _r._mma_fullformsympy_to_sympy(mform)

    def _from_fullformlist_to_sympy(self, full_form_list):
        return _r._mma_list_to_sympy(full_form_list)

    @property
    def _node_conversions(self):
        return _r._mma_node_conversions()
