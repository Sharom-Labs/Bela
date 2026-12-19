"""The Rust code printer, ``RustCodePrinter``. The printer is Rust
(``bela_printing::code::rust``); this is its class, and the
functions ``rust_code`` puts in place of ``floor`` and ``ceiling``.
"""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core.expr import Expr
from sympy_bela.core.function import Function
from sympy_bela.functions.elementary.integers import ceiling, floor
from sympy_bela.printing.codeprinter import CodePrinter

__all__ = ["RustCodePrinter", "TypeCast", "float_ceiling", "float_floor"]


class float_floor(floor):
    """
    Same as `sympy.floor`, but mimics the Rust behavior of returning a float rather than an integer
    """

    __slots__ = ()
    __new__ = Function.__new__
    _head = _r._rust_float_head("float_floor")


class float_ceiling(ceiling):
    """
    Same as `sympy.ceiling`, but mimics the Rust behavior of returning a float rather than an integer
    """

    __slots__ = ()
    __new__ = Function.__new__
    _head = _r._rust_float_head("float_ceiling")


class TypeCast(Expr):
    """
    The type casting operator of the Rust language.
    """

    # SymPy's ``self._assumptions = expr._assumptions``: an instance knows
    # what is known about its expression.
    _bela_delegate_facts = True

    def __init__(self, expr, type_) -> None:
        from sympy_bela.codegen.ast import integer
        from sympy_bela.printing.precedence import PRECEDENCE

        super().__init__()
        self.explicit = expr.is_integer and type_ is not integer
        if self.explicit:
            self.precedence = PRECEDENCE["Func"] + 10

    @property
    def expr(self):
        return self.args[0]

    @property
    def type_(self):
        return self.args[1]

    def sort_key(self, order=None):
        return self.args[0].sort_key(order=order)


_r._register_function(float_floor._head, float_floor)
_r._register_function(float_ceiling._head, float_ceiling)


class RustCodePrinter(CodePrinter):
    """A printer to convert SymPy expressions to strings of Rust code"""

    function_overrides = {  # noqa: RUF012 - SymPy's attribute
        "floor": (floor, float_floor),
        "ceiling": (ceiling, float_ceiling),
    }

    def __init__(self, settings={}):  # noqa: B006 - SymPy's signature
        super().__init__(settings)

    def _rewrite_known_functions(self, expr):
        return _r._rust_prepare(self, expr, False)


_r._install_print_methods(RustCodePrinter, "rust")
_r._native_install(RustCodePrinter, "RustCodePrinter")
