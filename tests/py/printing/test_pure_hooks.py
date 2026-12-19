"""Printer hooks and printed classes marked pure print the same bytes as
unmarked ones."""

import pytest
import sympy_bela.sympy as s
from sympy_bela._engine_tools import pure
from sympy_bela.sympy.printing.str import StrPrinter


def expression():
    x, y = s.symbols("pure_print_x pure_print_y")
    shared = x + y
    return s.Tuple(s.sin(shared), s.cos(shared), s.tan(shared), s.log(shared))


def printer_type(marked):
    class Printer(StrPrinter):
        def _print_Symbol(self, expr):
            return expr.name

    if marked:
        pure(Printer._print_Symbol)
    return Printer


def test_printing_equal_with_pure_hook():
    plain = printer_type(False)()
    cached = printer_type(True)()
    expr = expression()
    expected = plain.doprint(expr)
    assert cached.doprint(expr).encode() == expected.encode()


def test_pure_printer_method_for_unmarked_user_function():
    class Foo(s.Function):
        pass

    class Printer(StrPrinter):
        @pure
        def _print_Foo(self, expr):
            return "foo"

    x = s.Symbol("pure_print_foo_x")
    f = Foo(x)
    printer = Printer()
    assert printer.doprint(s.Tuple(f, f, f, f)) == "(foo, foo, foo, foo)"


def test_pure_printer_preserves_full_print_level():
    def make(marked):
        class Printer(StrPrinter):
            def _print_Symbol(self, expr):
                return f"{expr.name}@{self._print_level}"

        if marked:
            pure(Printer._print_Symbol)
        return Printer()

    x = s.Symbol("pure_level_x")
    shallow = s.Tuple(x, x, x)
    expr = s.Tuple(shallow, shallow, s.Tuple(shallow, shallow, shallow))
    assert make(True).doprint(expr) == make(False).doprint(expr)


def test_pure_opaque_class_printing():
    def make(marked):
        class Label(s.Expr):
            def _sympystr(self, printer):
                return "label"

        return pure(Label) if marked else Label

    x = s.Symbol("pure_opaque_print_x")
    plain, cached = make(False), make(True)
    a, b = plain(x), cached(x)
    assert s.sstr(s.Tuple(a, a, a, a)) == s.sstr(s.Tuple(b, b, b, b))


def test_unmarked_printer_keeps_all_side_effects():
    class Stateful(StrPrinter):
        count = 0

        def _print_Symbol(self, expr):
            self.count += 1
            return f"v{self.count}"

    x = s.Symbol("pure_print_stateful_x")
    assert Stateful().doprint(s.Tuple(x, x, x, x)) == "(v1, v2, v3, v4)"


def test_debug_detects_false_printer_promise(monkeypatch):
    class Stateful(StrPrinter):
        count = 0

        @pure
        def _print_Symbol(self, expr):
            self.count += 1
            return f"v{self.count}"

    monkeypatch.setenv("BELA_PURE_DEBUG", "1")
    x = s.Symbol("pure_print_debug_x")
    with pytest.raises(ValueError, match="declared pure.*different results"):
        Stateful().doprint(s.Tuple(x, x, x, x))
    assert s.sstr(x) == "pure_print_debug_x"


@pytest.mark.parametrize("render", [str, s.sstr])
def test_debug_detects_false_class_printing_promise(monkeypatch, render):
    @pure
    class Stateful(s.Function):
        prints = 0

        def _sympystr(self, printer):
            type(self).prints += 1
            return f"bad{type(self).prints}"

    x = s.Symbol("pure_class_print_debug_x")
    shared = s.sin(Stateful(x) + x)
    expr = s.Tuple(shared, shared, shared, shared)
    monkeypatch.setenv("BELA_PURE_DEBUG", "1")
    with pytest.raises(ValueError, match="declared pure.*different results"):
        render(expr)


def test_function_class_printing_purity():
    def make(marked):
        class F(s.Function):
            def _sympystr(self, printer):
                return "F(" + printer.doprint(self.args[0]) + ")"

        return pure(F) if marked else F

    x = s.Symbol("pure_class_print_x")
    plain, cached = make(False), make(True)

    def expr(cls):
        shared = cls(x)
        return s.Tuple(s.sin(shared), s.cos(shared), s.tan(shared), s.log(shared))

    expected = s.sstr(expr(plain))
    assert s.sstr(expr(cached)) == expected
