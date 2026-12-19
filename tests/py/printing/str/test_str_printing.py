"""``sstr``, ``srepr``, ``sstrrepr``, the printer classes and their
settings print exactly as SymPy's."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


def build(lib, src):
    x, y, z = lib.symbols("x y z")
    ns = public(lib)
    ns.update(x=x, y=y, z=z, f=lib.Function("f"))
    return eval(src, ns)


POLY = "x**2 + x*y + y**3 + 1"

# (printer, expression, settings)
CASES = [
    ("sstr", "[1.0, x, 'a']", {}),
    ("sstr", "(1.5, x)", {}),
    ("sstr", "{x: 1.5, y: 2}", {}),
    ("sstr", "{x, y, 1}", {}),
    ("sstr", "frozenset([x])", {}),
    ("sstr", "set()", {}),
    ("sstr", "Float('0.3')*x", {"full_prec": True}),
    ("sstr", "[Float('0.3')]", {"full_prec": True}),
    ("sstr", "Float('100')", {"full_prec": False, "min": -2, "max": 2}),
    ("sstr", "Float('100')", {"full_prec": False, "min": -2, "max": 3}),
    ("sstr", "Float('0.099')", {"min": -2, "max": 3}),
    ("sstr", "f(1.329294)", {"dps": 3}),
    ("sstr", "pi.evalf(30)*x", {"dps": 5}),
    ("sstr", "x**2", {"sympy_integers": True}),
    ("sstr", "-3*x/4", {"sympy_integers": True}),
    ("sstr", "x + 1", {"sympy_integers": True}),
    ("sstr", "S(0)", {"sympy_integers": True}),
    ("sstr", "1/x + 1/sqrt(y)", {"sympy_integers": True}),
    ("sstr", "x**Rational(1, 3)", {"sympy_integers": True}),
    ("sstr", "[1, x]", {"sympy_integers": True}),
    ("sstr", POLY, {"order": "lex"}),
    ("sstr", POLY, {"order": "grlex"}),
    ("sstr", POLY, {"order": "rev-grlex"}),
    ("sstr", POLY, {"order": "grevlex"}),
    ("sstr", POLY, {"order": "ilex"}),
    ("sstr", POLY, {"order": "old"}),
    ("sstr", POLY, {"order": "none"}),
    ("sstr", "3*x**3*y", {"order": "old"}),
    ("sstr", "-3*x**3*y/z", {"order": "none"}),
    ("sstr", "sin(x**2 + 1 + y)", {"order": "old"}),
    ("sstr", "x", {"abbrev": True}),
    # Interval endpoints go through format(): a Float's Decimal string.
    ("sstr", "Interval(Float('1e-20'), Float('2.5'))", {}),
    ("sstr", "Interval.Lopen(Float('-1e30'), oo)", {}),
    ("sstr", "Interval(Float('0.0000001'), 1)", {"full_prec": False}),
    ("sstr", "Interval(-Float('1e-3', 3), x)", {}),
    ("sstrrepr", "['a', 'b', x]", {}),
    ("sstrrepr", "'abc'", {}),
    ("srepr", "x**2 + 1", {"order": "lex"}),
    ("srepr", "x**2 + 1", {"order": "old"}),
    ("srepr", "x**2 + 1", {"order": "none"}),
    ("srepr", "3*x**3*y", {"order": "old"}),
    ("srepr", "-3*x**3*y", {"order": "none"}),
    ("srepr", "{x: [y, (1,)]}", {}),
    ("srepr", "set()", {}),
    ("srepr", "Function('f')", {}),
    ("srepr", "sin", {}),
    ("srepr", "Matrix([[x, 1]])", {}),
    ("sstr", "ImmutableSparseMatrix([[25, 15, -5], [15, x, 0], [-5, 0, 11]])", {}),
    ("sstr", "Q.hermitian(ImmutableSparseMatrix([[0, x], [0, 0]]))", {}),
    ("srepr", "(1/x).as_poly()", {}),
    ("srepr", "Poly(x**2 + y, x)", {}),
    ("latex", POLY, {"order": "lex"}),
    ("latex", POLY, {"order": "rev-lex"}),
    ("latex", POLY, {"order": "none"}),
]


@pytest.mark.parametrize(("printer", "src", "settings"), CASES)
def test_printer(printer, src, settings):
    ours = getattr(sympy_bela, printer)(build(sympy_bela, src), **settings)
    assert ours == getattr(sympy, printer)(build(sympy, src), **settings)


@pytest.mark.parametrize(
    "order",
    [
        None,
        "lex",
        "grlex",
        "grevlex",
        "ilex",
        "igrlex",
        "igrevlex",
        "rev-lex",
        "rev-grlex",
    ],
)
@pytest.mark.parametrize(
    "src",
    [
        "x**3 + x**2*y + 3*x*y**3 + y**4",
        "x**2*y*z + x*y**3 + z**4 + 2*x + 1",
        "sin(x) + x**2 + 3",
        "1 - x",
        "x",
    ],
)
def test_as_ordered_terms(src, order):
    ours = build(sympy_bela, src).as_ordered_terms(order=order)
    theirs = build(sympy, src).as_ordered_terms(order=order)
    assert [str(t) for t in ours] == [str(t) for t in theirs]


def test_srepr_rejects_unknown_setting():
    with pytest.raises(TypeError):
        sympy_bela.srepr(sympy_bela.Symbol("x"), method="garbage")


def _subclasses(lib):
    if lib is sympy_bela:
        from sympy_bela.sympy.printing.repr import ReprPrinter
        from sympy_bela.sympy.printing.str import StrPrinter
    else:
        from sympy.printing.repr import ReprPrinter
        from sympy.printing.str import StrPrinter

    class P(StrPrinter):
        def _print_Symbol(self, expr):
            return expr.name.upper()

        def _print_Pow(self, expr):
            return f"pow({super()._print_Pow(expr)})"

    class R(ReprPrinter):
        def _print_Symbol(self, expr):
            return "S_" + expr.name

    return P, R


@pytest.mark.parametrize("src", ["x**2 + y", "[x, Float(1.5), (y,)]", "sin(x)/y**3"])
def test_printer_subclasses(src):
    (p1, r1), (p2, r2) = _subclasses(sympy_bela), _subclasses(sympy)
    e1, e2 = build(sympy_bela, src), build(sympy, src)
    assert p1().doprint(e1) == p2().doprint(e2)
    assert r1().doprint(e1) == r2().doprint(e2)


UNEVALUATED = [
    "x + 3 - 2",
    "(x+4)*2*x*7",
    "4/2",
    "4/-2",
    "-4/-2",
    "-2*3/-1",
    "-2*3/-1/2",
    "4/2/1",
    "-2/-1/2",
    "2*3*4**(-2*3)",
    "2*3*1*4**(-2*3)",
    "-x",
    "2*sqrt(4)",
    "x**2/x",
    "sin(pi)",
    "x - x",
    "2.5*x - 1",
    "x < 2",
    "1 < x < 2",
    "x | y",
    "Integer(2)*3",
    "exp(0)",
    "f(x)",
    "-(x+1)",
    "1/2",
    "x/2/y",
    "x == 1",
    "cos(0) + log(1)",
    "Abs(-2)",
]


@pytest.mark.parametrize("src", UNEVALUATED)
def test_sympify_evaluate_false(src):
    ours = sympy_bela.sympify(src, evaluate=False)
    theirs = sympy.sympify(src, evaluate=False)
    expected_text = "1 < x < 2" if src == "1 < x < 2" else str(theirs)
    assert str(ours) == expected_text
    assert sympy_bela.srepr(ours) == sympy.srepr(theirs)
    assert sympy_bela.srepr(ours, order="none") == sympy.srepr(theirs, order="none")


@pytest.mark.parametrize(
    "src", ["0.1[23]", "5.1[666]", "-5.1[666]", "0.[9]", "-0.[9]", ".[3]", "12.34[5]*x"]
)
def test_repeated_decimals(src):
    assert sympy_bela.srepr(sympy_bela.S(src)) == sympy.srepr(sympy.S(src))
    assert sympy_bela.srepr(sympy_bela.S(src, rational=1)) == sympy.srepr(
        sympy.S(src, rational=1)
    )


def test_xor_args_ordered():
    # Retain the literal 1.14 behavior, but adopt master's opt-out semantics
    # on the identical native inputs. Default construction stays ordered.
    x, y = sympy.symbols("x y")
    assert str(sympy.Xor(y, x, evaluate=False)) == "x ^ y"
    with sympy.evaluate(False):
        assert sympy.Xor(y, x).args == (x, y)
    x, y = sympy_bela.symbols("x y")
    assert str(sympy_bela.Xor(y, x, evaluate=False)) == "y ^ x"
    with sympy_bela.evaluate(False):
        assert sympy_bela.Xor(y, x).args == (y, x)
    assert sympy_bela.Xor(y, x).args == (x, y)
    assert str(sympy_bela.Xor(y, x)) == "x ^ y"


def test_as_dummy():
    n = sympy_bela.Symbol("n", integer=True)
    d = n.as_dummy()
    assert sympy_bela.srepr(d) == f"Dummy('n', dummy_index={d.dummy_index})"


POLYS = [
    "Poly(x/y, x)",
    "Poly(x*y + z/2, x)",
    "Poly(2.0*x + y)",
    "Poly(x**2 + 2*x, x)",
    "Poly(I*x + y, x)",
    "Poly(x*sin(y), x)",
    "Poly(x/(y*z) + 1, x)",
    "Poly([y, 1, z, 2, 3], x)",
    "Poly([y, 1, y + z, 2, 3], x)",
    "Poly([0, 1, 2], x)",
    "Poly([], x)",
    "Poly([Rational(1, 2), 1], x)",
    "Poly({(2,): 1, (0,): 3}, x)",
    "Poly({2: 1, 0: 3}, x)",
    "Poly({(1, 2): z, (0, 0): 1}, x, y)",
    "Poly(z*x**3 + x**2*y - x*y - z*y**3 - 2*x*y**2 + y - z*x + 1, (x, y))",
]


@pytest.mark.parametrize("src", POLYS)
def test_poly_printing(src):
    ours, theirs = build(sympy_bela, src), build(sympy, src)
    assert sympy_bela.sstr(ours) == sympy.sstr(theirs)
    assert sympy_bela.latex(ours) == sympy.latex(theirs)
    assert sympy_bela.pretty(ours) == sympy.pretty(theirs)
    assert sympy_bela.latex(ours.get_domain()) == sympy.latex(theirs.get_domain())


def _code_printers(lib):
    from importlib import import_module

    pc = import_module(lib.__name__ + ".printing.pycode")
    npm = import_module(lib.__name__ + ".printing.numpy")
    lr = import_module(lib.__name__ + ".printing.lambdarepr")
    st = import_module(lib.__name__ + ".printing.str")
    return [
        pc.PythonCodePrinter,
        pc.MpmathPrinter,
        pc.SymPyPrinter,
        pc.CmathPrinter,
        npm.NumPyPrinter,
        npm.SciPyPrinter,
        lr.LambdaPrinter,
        st.StrPrinter,
    ]


MATRICES = [
    "Matrix([[x % 2, 1.5], [sqrt(x), 2]])",
    "Matrix(0, 2, [])",
    "Matrix(0, 0, [])",
    "Matrix([1, 2])",
    "[Matrix([[x]]), x]",
    "(Matrix([[x]]),)",
]


@pytest.mark.parametrize("src", MATRICES)
@pytest.mark.parametrize("i", range(7))
def test_code_printer_matrices(src, i):
    if i == 3 and "." in src:
        pytest.skip("SymPy's CmathPrinter recurses on floats")
    ours = _code_printers(sympy_bela)[i]().doprint(build(sympy_bela, src))
    assert ours == _code_printers(sympy)[i]().doprint(build(sympy, src))


POWS = [
    "sqrt(x)",
    "1/sqrt(x)",
    "x**Rational(3, 2)",
    "1/x",
    "x**-2",
    "sqrt(x + 1)",
    "x**x",
    "x**2.5",
]


@pytest.mark.parametrize("src", POWS)
@pytest.mark.parametrize("i", range(8))
def test_print_pow_rational(src, i):
    if i == 3 and "." in src:
        pytest.skip("SymPy's CmathPrinter recurses on floats")
    p1, p2 = _code_printers(sympy_bela)[i](), _code_printers(sympy)[i]()
    e1, e2 = build(sympy_bela, src), build(sympy, src)
    for rational in (True, False):
        ours = p1._print_Pow(e1, rational=rational)
        assert ours == p2._print_Pow(e2, rational=rational)


@pytest.mark.parametrize("src", ["1.5*x", "1.5*x + y", "x**2.5", "[1.5*x]"])
@pytest.mark.parametrize("full_prec", ["auto", True, False])
def test_direct_print_method(src, full_prec):
    # A _print_<Class> method called directly prints its node at level 0.
    p1 = _code_printers(sympy_bela)[-1]({"full_prec": full_prec})
    p2 = _code_printers(sympy)[-1]({"full_prec": full_prec})
    e1, e2 = build(sympy_bela, src), build(sympy, src)
    assert p1.doprint(e1) == p2.doprint(e2)
    if not isinstance(e2, list):
        name = "_print_" + type(e2).__name__
        assert getattr(p1, name)(e1) == getattr(p2, name)(e2)


@pytest.mark.parametrize("src", ["-B*A", "5/1", "x + 0.1[3]", "f(x)**2", "2*x - y/3"])
@pytest.mark.parametrize("evaluate", [True, False])
def test_parse_expr(src, evaluate):
    from sympy.parsing.sympy_parser import parse_expr as theirs
    from sympy_bela.sympy.parsing.sympy_parser import parse_expr as ours

    e1, e2 = ours(src, evaluate=evaluate), theirs(src, evaluate=evaluate)
    assert sympy_bela.srepr(e1) == sympy.srepr(e2)
    assert sympy_bela.latex(e1) == sympy.latex(e2)


def test_container_printer_overrides_and_iteration_order():
    from sympy_bela.sympy.printing.repr import ReprPrinter
    from sympy_bela.sympy.printing.str import StrPrinter

    calls = []

    class Printer(StrPrinter):
        def _print_int(self, value):
            calls.append(value)
            return f"i{value}"

    assert Printer().doprint({2: 4, 1: 3}) == "{i1: i3, i2: i4}"
    assert calls == [1, 3, 2, 4]
    assert ReprPrinter().doprint((1,)) == "(1,)"


def test_printer_hook_error_and_level_restore():
    from sympy_bela.sympy.printing.str import StrPrinter

    failure = RuntimeError("same object")

    class Printer(StrPrinter):
        def _print_Symbol(self, expr):
            raise failure

    p = Printer()
    with pytest.raises(RuntimeError) as caught:
        p.doprint(sympy_bela.Symbol("x") + 1)
    assert caught.value is failure
    assert p._print_level == 0


def test_default_path_respects_live_class_printmethod(monkeypatch):
    x = sympy_bela.Symbol("x")
    assert repr(x) == "x"
    monkeypatch.setattr(
        sympy_bela.Symbol, "_sympystr", lambda self, p: "custom", raising=False
    )
    assert sympy_bela.sstr(x) == "custom"
    assert str(x) == repr(x) == "custom"
    assert repr([(x,)]) == "[(custom,)]"


@pytest.mark.parametrize(
    "source,text",
    [
        ("Gt(x, 0)", "0 < x"),
        ("Ge(x, 0)", "0 <= x"),
        ("And(Gt(x, 0), Ge(y, x), Lt(y, 1))", "0 < x <= y < 1"),
        ("And(Lt(x, y), Le(z, y))", None),  # a fork cannot become a chain
        ("And(Lt(x, y), Lt(y, x), evaluate=False)", None),  # nor a cycle
        ("And(Lt(x, y), Le(z, 1))", None),  # nor disconnected edges
        ("Or(And(Lt(0, x), Lt(x, 1)), Lt(y, 2))", None),  # nested chain
    ],
)
def test_ordering_display_can_be_parsed_without_losing_bounds(source, text):
    original = build(sympy_bela, source)
    printed = str(original)
    if text is not None:
        assert printed == text
    rebuilt = sympy_bela.sympify(printed)

    def bounds(expr):
        if isinstance(expr, sympy_bela.And | sympy_bela.Or):
            return expr.func, frozenset(map(bounds, expr.args))
        return expr.canonical

    assert bounds(rebuilt) == bounds(original)
    assert sympy_bela.sympify(sympy_bela.srepr(original)) == original


def test_str_settings_and_order_errors():
    from sympy.printing.str import StrPrinter as Reference
    from sympy_bela.sympy.printing.str import StrPrinter

    for options in ({"order": "lex"}, {"full_prec": True}, {"sympy_integers": True}):
        assert StrPrinter(options).doprint(sympy_bela.Integer(3)) == Reference(
            options
        ).doprint(sympy.Integer(3))
    with pytest.raises(ValueError):
        StrPrinter({"order": "not-an-order"}).doprint(sympy_bela.Symbol("x"))


@pytest.mark.parametrize(
    ("sympy_integers", "text"),
    [(False, "[(-1, 0), (1,)]"), (True, "[(S(-1), 0), (S(1),)]")],
)
def test_sstr_keeps_python_and_symbolic_integers_distinct_in_rows(sympy_integers, text):
    rows = [(sympy_bela.Integer(-1), 0), (sympy_bela.Integer(1),)]
    assert sympy_bela.sstr(rows, sympy_integers=sympy_integers) == text


def test_atom_text_slots_respect_live_printer_settings(monkeypatch):
    from sympy_bela.sympy.printing.printer import Printer
    from sympy_bela.sympy.printing.str import StrPrinter

    one = sympy_bela.Integer(1)
    assert repr(one) == "1"
    with monkeypatch.context() as settings:
        settings.setitem(StrPrinter._default_settings, "sympy_integers", True)
        assert repr(one) == "S(1)"
    assert repr(one) == "1"
    monkeypatch.setitem(Printer._global_settings, "sympy_integers", True)
    assert str(one) == "S(1)"


def test_atom_text_slots_respect_a_rebound_sstr(monkeypatch):
    from sympy_bela.printing import str as str_module

    one = sympy_bela.Integer(1)
    assert repr(one) == "1"
    with monkeypatch.context() as module:
        module.setattr(str_module, "sstr", lambda obj, **options: "custom")
        assert repr(one) == "custom"
    assert repr(one) == "1"


def test_nested_string_printers_preserve_atom_settings():
    f = sympy_bela.Float("1.250")
    values = [{sympy_bela.Symbol("x"): (f, sympy_bela.Rational(-2, 3), "a\nb")}]
    assert sympy_bela.sstr(f) == "1.25000000000000"
    assert sympy_bela.sstr(values, sympy_integers=True) == "[{x: (1.25, S(-2)/3, a\nb)}]"
    assert sympy_bela.sstrrepr(values, full_prec=True) == "[{x: (1.25000000000000, -2/3, 'a\\nb')}]"
