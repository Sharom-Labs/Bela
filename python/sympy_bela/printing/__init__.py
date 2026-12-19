"""SymPy's printers: ``str``, ``srepr``, ``latex``, the 2D
``pretty``/``pprint`` and the code printers, all printed in Rust."""

from sympy_bela.printing.codeprinter import (
    ccode,
    cxxcode,
    fcode,
    print_ccode,
    print_fcode,
    rust_code,
)
from sympy_bela.printing.glsl import glsl_code, print_glsl
from sympy_bela.printing.jscode import jscode, print_jscode
from sympy_bela.printing.julia import julia_code
from sympy_bela.printing.latex import latex, multiline_latex, print_latex
from sympy_bela.printing.maple import maple_code, print_maple_code
from sympy_bela.printing.mathematica import mathematica_code
from sympy_bela.printing.octave import octave_code
from sympy_bela.printing.pretty import pprint, pprint_use_unicode, pretty, pretty_print
from sympy_bela.printing.pycode import pycode
from sympy_bela.printing.rcode import print_rcode, rcode
from sympy_bela.printing.repr import srepr
from sympy_bela.printing.str import StrPrinter, sstr, sstrrepr

__all__ = [
    "StrPrinter",
    "ccode",
    "cxxcode",
    "fcode",
    "glsl_code",
    "jscode",
    "julia_code",
    "latex",
    "maple_code",
    "mathematica_code",
    "multiline_latex",
    "octave_code",
    "pprint",
    "pprint_use_unicode",
    "pretty",
    "pretty_print",
    "print_ccode",
    "print_fcode",
    "print_glsl",
    "print_jscode",
    "print_latex",
    "print_maple_code",
    "print_rcode",
    "pycode",
    "rcode",
    "rust_code",
    "srepr",
    "sstr",
    "sstrrepr",
]

from sympy_bela.printing.pretty import pager_print, pprint_try_use_unicode
from sympy_bela.printing.python import print_python, python

__all__ += ["pager_print", "pprint_try_use_unicode", "print_python", "python"]

from sympy_bela.printing.mathml import mathml, print_mathml

__all__ += ["mathml", "print_mathml"]

from sympy_bela.printing.dot import dotprint

__all__ += ["dotprint"]

from sympy_bela.printing.tree import print_tree

__all__ += ["print_tree"]

from sympy_bela.printing.tableform import TableForm

__all__ += ["TableForm"]

from sympy_bela.printing.smtlib import smtlib_code

__all__ += ["smtlib_code"]

from sympy_bela.printing.gtk import print_gtk

__all__ += ["print_gtk"]
