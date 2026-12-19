"""The printer framework (``Printer`` dispatch and settings, precedence,
conventions) behaves exactly as SymPy's."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from inequality_display import display_expected
from module_namespace import public

EXPRS = [
    "x + y",
    "-x",
    "x*y",
    "-2*x*y",
    "x**y",
    "Rational(-1, 2)",
    "Rational(1, 2)",
    "S(-3)",
    "S(3)",
    "Float(-1.5)",
    "Float(1.5)",
    "sin(x)",
    "Abs(x)",
    "Mod(x, y)",
    "Max(x, y)",
    "Min(x, y)",
    "Eq(x, y)",
    "Ne(x, y)",
    "x < y",
    "And(x < 1, y < 1)",
    "Or(x < 1, y < 1)",
    "Not(x < 1)",
    "Xor(x < 1, y < 1)",
    "Implies(x < 1, y < 1)",
    "Piecewise((x, x > 0), (y, True))",
    "Sum(x, (x, 1, 2))",
    "Derivative(sin(x)*y, x)",
    "Interval(0, 1)",
    "Union(Interval(0, 1), Interval(2, 3))",
    "oo",
    "-oo",
    "pi",
    "f(x)",
    "Tuple(x, y)",
    "Matrix([[x]])",
    "[x, y]",
    "(x,)",
    "{x: 1}",
    "'abc'",
    "3",
]


def build(lib, src):
    x, y = lib.symbols("x y")
    ns = public(lib)
    ns.update(x=x, y=y, f=lib.Function("f"))
    return eval(src, ns)


def module(lib, name):
    return import_module(f"{lib.__name__}.printing.{name}")


@pytest.mark.parametrize("src", EXPRS)
@pytest.mark.parametrize("fn", ["precedence", "precedence_traditional"])
def test_precedence(src, fn):
    ours = getattr(module(sympy_bela, "precedence"), fn)(build(sympy_bela, src))
    theirs = getattr(module(sympy, "precedence"), fn)(build(sympy, src))
    assert ours == theirs


@pytest.mark.parametrize(
    "table", ["PRECEDENCE", "PRECEDENCE_VALUES", "PRECEDENCE_TRADITIONAL"]
)
def test_precedence_tables(table):
    ours = getattr(module(sympy_bela, "precedence"), table)
    theirs = getattr(module(sympy, "precedence"), table)
    assert ours == theirs
    assert list(ours) == list(theirs)


def test_precedence_functions():
    ours = module(sympy_bela, "precedence").PRECEDENCE_FUNCTIONS
    theirs = module(sympy, "precedence").PRECEDENCE_FUNCTIONS
    assert list(ours) == list(theirs)
    for src in ["-x", "x*y", "S(-2)", "Rational(1, 3)", "Float(-2.5)"]:
        name = {"-": "Mul", "x": "Mul", "S": "Integer", "R": "Rational"}.get(
            src[0], "Float"
        )
        assert ours[name](build(sympy_bela, src)) == theirs[name](build(sympy, src))


class _Prec:
    precedence = 7


def test_precedence_attribute():
    for lib in (sympy_bela, sympy):
        assert module(lib, "precedence").precedence(_Prec()) == 7


# split_super_sub("") is asserted by the guarded upstream
# test_conventions.py::test_super_sub.
NAMES = [
    "a_x^1",
    "var_sub1__sup_sub2",
    "x12",
    "alpha_1_2",
    "x__a__b",
    "x_1^2__3",
    "αβ12",
    "x1y",
    "__x",
    "_",
    "x^",
    "x²3",
    "a１２",
    "x_",
    "x__",
]


@pytest.mark.parametrize("name", NAMES)
def test_split_super_sub(name):
    ours = module(sympy_bela, "conventions").split_super_sub(name)
    theirs = module(sympy, "conventions").split_super_sub(name)
    assert ours == theirs


@pytest.mark.parametrize(
    "src",
    [
        "x*y",
        "x",
        "Derivative(Derivative(f(x, y), x), y)",
    ],
)
def test_requires_partial(src):
    ours = module(sympy_bela, "conventions").requires_partial(build(sympy_bela, src))
    theirs = module(sympy, "conventions").requires_partial(build(sympy, src))
    assert ours == theirs


def _custom_printers(lib):
    StrPrinter = module(lib, "str").StrPrinter
    ReprPrinter = module(lib, "repr").ReprPrinter

    class Upper(StrPrinter):
        def _print_Symbol(self, expr):
            return expr.name.upper()

    class Expr(StrPrinter):
        def _print_Expr(self, expr):
            return "<expr>"

    class Level(StrPrinter):
        def _print_Symbol(self, expr):
            return f"{expr.name}{self._print_level}"

    class Terms(StrPrinter):
        def _as_ordered_terms(self, expr, order=None):
            return sorted(expr.args, key=str, reverse=True)

    class Repr(ReprPrinter):
        def _print_Integer(self, expr):
            return f"I{expr}"

    return [Upper, Expr, Level, Terms, Repr]


@pytest.mark.parametrize(
    "src",
    [
        "x + 2*y**3",
        "[x, (y, 1)]",
        "sin(x)/y",
        "Sum(x, (x, 1, y))",
        "{x: y}",
        "Derivative(f(x, y), (x, 2), y)",
        "Subs(f(x, y), (x, y), (1, 2))",
        "Piecewise((x, x > 0), (y, True))",
        "-x + sin(x)**2/y",
    ],
)
@pytest.mark.parametrize("i", range(5))
def test_custom_printer(src, i):
    ours = _custom_printers(sympy_bela)[i]().doprint(build(sympy_bela, src))
    theirs = _custom_printers(sympy)[i]().doprint(build(sympy, src))
    assert ours == display_expected(__name__, theirs)


def test_global_settings():
    for lib in (sympy_bela, sympy):
        Printer = module(lib, "printer").Printer
        StrPrinter = module(lib, "str").StrPrinter
        saved = dict(Printer._global_settings)
        try:
            Printer.set_global_settings(order="old", unknown=1, full_prec=None)
            p = StrPrinter()
            assert p._settings["order"] == "old"
            assert "unknown" not in p._settings
            assert p.order == "old"
        finally:
            Printer._global_settings.clear()
            Printer._global_settings.update(saved)
        with pytest.raises(TypeError, match="Unknown setting 'bogus'"):
            StrPrinter({"bogus": 1})
        with pytest.raises(AttributeError):
            _ = Printer().order


def test_printer_context():
    for lib in (sympy_bela, sympy):
        printer_context = module(lib, "printer").printer_context
        p = module(lib, "str").StrPrinter()
        with printer_context(p, a=1):
            assert p._context == {"a": 1}
        assert p._context == {}


def test_old_order():
    for src in ["x**3 + 2*x**2 + x + 3", "y + x*y**2 + 1/x + Order(x**4)"]:
        e = {lib: build(lib, src) for lib in (sympy_bela, sympy)}
        ours = module(sympy_bela, "str").StrPrinter()._as_ordered_terms(e[sympy_bela], "old")
        theirs = module(sympy, "str").StrPrinter()._as_ordered_terms(e[sympy], "old")
        assert [str(t) for t in ours] == [str(t) for t in theirs]
