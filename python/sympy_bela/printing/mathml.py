"""SymPy's MathML printers: ``MathMLContentPrinter``,
``MathMLPresentationPrinter``, ``mathml`` and ``print_mathml``.

Printing is done in Rust (``bela_printing::mathml``, driven by
``crates/bela-py/src/printing/mathml``). As in SymPy, ``_print`` returns
``xml.dom.minidom`` nodes of the printer's ``dom``, whose text nodes are
written unescaped (so entities such as ``&InvisibleTimes;`` survive);
``doprint`` returns the XML string. The printers' ``_print_<Class>``
methods are Rust methods, so a subclass can override any of them; Rust
calls back into the subclass's methods and into objects'
``_mathml_content`` / ``_mathml_presentation``.
"""

from __future__ import annotations

import sys
from typing import Any, ClassVar

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.printer import Printer

_tag_native = _r._native_function("slim_pr2.mathml.tag", _r)
_split_native = _r._native_function("slim_pr2.mathml.split", _r)
_separated_native = _r._native_function("slim_pr2.mathml.separated", _r)
_parenthesize_native = _r._native_function("slim_pr2.mathml.parenthesize", _r)
_pretty_native = _r._native_function("slim_pr2.mathml.pretty", _r)

__all__ = [
    "MathMLContentPrinter",
    "MathMLPresentationPrinter",
    "MathMLPrinter",
    "MathMLPrinterBase",
    "mathml",
    "print_mathml",
]


def _dom_type(name):
    if name not in globals():
        from sympy_bela.printing import _mathml_dom

        globals().setdefault(name, getattr(_mathml_dom, name))
    return globals()[name]


def _raw_text_node(dom, data):
    node = _dom_type("_RawText")()
    node.data = data
    node.ownerDocument = dom
    return node


class MathMLPrinterBase(Printer):
    """Contains common code required for MathMLContentPrinter and
    MathMLPresentationPrinter.
    """

    _default_settings: ClassVar[dict[str, Any]] = {
        "order": None,
        "encoding": "utf-8",
        "fold_frac_powers": False,
        "fold_func_brackets": False,
        "fold_short_frac": None,
        "inv_trig_style": "abbreviated",
        "ln_notation": False,
        "long_frac_ratio": None,
        "mat_delim": "[",
        "mat_symbol_style": "plain",
        "mul_symbol": None,
        "root_notation": True,
        "symbol_names": {},
        "mul_symbol_mathml_numbers": "&#xB7;",
        "disable_split_super_sub": False,
    }

    def __init__(self, settings=None):
        Printer.__init__(self, settings)
        self.dom = _dom_type("Document")()
        self.dom.createTextNode = lambda data: _raw_text_node(self.dom, data)

    def doprint(self, expr):
        """
        Prints the expression as MathML.
        """
        return _r._mathml_doprint(self, expr)

    def _split_super_sub(self, name):
        return _split_native(self, name)

    def mathml_tag(self, e):
        """Returns the MathML tag for an expression."""
        return _tag_native(self, e)


class MathMLContentPrinter(MathMLPrinterBase):
    """Prints an expression to the Content MathML markup language.

    References: https://www.w3.org/TR/MathML2/chapter4.html
    """

    printmethod = "_mathml_content"


class MathMLPresentationPrinter(MathMLPrinterBase):
    """Prints an expression to the Presentation MathML markup language.

    References: https://www.w3.org/TR/MathML2/chapter3.html
    """

    printmethod = "_mathml_presentation"

    def _l_paren(self):
        return _r._mathml_mo(self, "(")

    def _r_paren(self):
        return _r._mathml_mo(self, ")")

    def _l_brace(self):
        return _r._mathml_mo(self, "{")

    def _r_brace(self):
        return _r._mathml_mo(self, "}")

    def _comma(self):
        return _r._mathml_mo(self, ",")

    def _bar(self):
        return _r._mathml_mo(self, "|")

    def _semicolon(self):
        return _r._mathml_mo(self, ";")

    def _paren_comma_separated(self, *args):
        return _separated_native(self, args, ",")

    def _paren_bar_separated(self, *args):
        return _separated_native(self, args, "|")

    def parenthesize(self, item, level, strict=False):
        return _parenthesize_native(self, item, level, strict)


_r._install_print_methods(MathMLContentPrinter, "mathml_content")
_r._install_print_methods(MathMLPresentationPrinter, "mathml_presentation")


mathml = _r._native_function("mathml", sys.modules[__name__])


def print_mathml(expr, printer="content", **settings):
    """
    Prints a pretty representation of the MathML code for expr. If printer is
    presentation then prints Presentation MathML else prints content MathML.

    Examples
    ========

    >>> ##
    >>> from sympy_bela.sympy import print_mathml
    >>> from sympy_bela.abc import x
    >>> print_mathml(x+1) #doctest: +NORMALIZE_WHITESPACE
    <apply>
        <plus/>
        <ci>x</ci>
        <cn>1</cn>
    </apply>
    >>> print_mathml(x+1, printer='presentation')
    <mrow>
        <mi>x</mi>
        <mo>+</mo>
        <mn>1</mn>
    </mrow>

    """
    if printer == "presentation":
        s = MathMLPresentationPrinter(settings)
    else:
        s = MathMLContentPrinter(settings)
    print(_pretty_native(s, expr))


# For backward compatibility
MathMLPrinter = MathMLContentPrinter


def __getattr__(name):
    if name in {"Document", "Text", "_RawText"}:
        return _dom_type(name)
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}", name=name)


def __dir__():
    return sorted({*globals(), "Document", "Text", "_RawText"})
