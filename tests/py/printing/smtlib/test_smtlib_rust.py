"""``smtlib_code`` (the Rust SMT-LIB printer) prints exactly as SymPy's:
handpicked systems under each option, the warnings logged, the errors
raised, and ``SMTLibPrinter`` subclasses."""

from typing import Callable  # noqa: UP035 (SymPy's examples use typing's)

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from inequality_display import display_expected
from module_namespace import public


def build(lib, src):
    x, y, z = lib.symbols("x y z")
    ns = public(lib)
    ns.update(
        x=x,
        y=y,
        z=z,
        a=lib.Symbol("a", integer=True),
        b=lib.Symbol("b", real=True),
        c=lib.Symbol("c"),
        f=lib.Function("f"),
        g=lib.Function("g"),
        Callable=Callable,
    )
    return eval(src, ns)


def run(lib, src, **kw):
    """`smtlib_code(<src>, **kw)` (the kwargs evaluated too), or the class
    of the error raised, with the warnings (sorted: SymPy logs a set's
    symbols in hash order)."""
    warns = []
    kwargs = {k: build(lib, v) for k, v in kw.items()}
    try:
        out = lib.smtlib_code(build(lib, src), log_warn=warns.append, **kwargs)
    except Exception as e:  # noqa: BLE001 (comparing the error raised)
        return type(e).__name__, sorted(warns)
    return out, sorted(warns)


CASES = [
    ("Rational(3, -7)", {}),
    ("x + Rational(3, 7)", {"auto_declare": "False"}),
    ("[Eq(x, y), Ne(x, y), Le(x, y), Lt(x, y), Gt(x, y), Ge(x, y)]", {}),
    ("[Q.eq(x, y), Q.ne(x, y), Q.lt(x, y), Q.ge(x, y)]", {}),
    ("[Q.positive(x), Q.negative(x), Q.zero(x), Q.nonzero(x)]", {}),
    ("[Q.nonpositive(x), Q.nonnegative(x)]", {}),
    ("Q.complex(x)", {}),
    ("sin(x)**cos(x)", {}),
    ("exp(x) + log(y) + atan2(x, y) + Min(x, y)", {}),
    (
        "Abs(x)",
        {
            "symbol_table": "{x: int, y: bool}",
            "known_types": "{int: 'INTEGER_TYPE'}",
            "known_functions": "{Abs: 'ABSOLUTE_VALUE_OF'}",
        },
    ),
    ("f(x)", {"symbol_table": "{f: Callable[[bool], float]}"}),
    ("f(x)", {"symbol_table": "{f: Callable[[bool], bool]}"}),
    ("Eq(f(x, z), y)", {"symbol_table": "{f: Callable[[int, bool], bool]}"}),
    (
        "Eq(f(x, z), y)",
        {"known_functions": "{f: 'MY_KNOWN_FUN', Eq: '=='}"},
    ),
    ("f(1)", {}),
    ("x**(y**3)", {}),
    ("[Eq(a < 2, c), Eq(b > a, c), c & True]", {}),
    ("1/(2*a*3.5)**(a - b**a)/(a**2 + b)", {}),
    (
        "Mul(-2, c, Pow(Mul(b, b, evaluate=False), -1, evaluate=False), evaluate=False)",
        {},
    ),
    ("x - y", {}),
    ("-x", {}),
    ("1/pi", {"known_constants": "{pi: 'MY_PI'}"}),
    (
        "Add(S.Zero, S.One, S.NegativeOne, S.Half, S.Exp1, S.Pi, S.GoldenRatio, evaluate=False)",
        {"known_functions": "{Add: 'plus'}", "precision": "3"},
    ),
    (
        "Add(S.Half, S.Exp1, S.Pi, S.EulerGamma, evaluate=False)",
        {"known_constants": "{S.Exp1: 'e'}"},
    ),
    ("(x & ~y) | (z > 3)", {}),
    ("Xor(x, y) >> Implies(y, z)", {}),
    ("ITE(x, y, z)", {}),
    (
        "[Eq(f(x), y), Eq(g(f(x)), z)]",
        {"symbol_table": "{f: Callable[[float], int], g: Callable[[int], bool]}"},
    ),
    ("Piecewise((x**2, x < 1), (x**3, x < 2), (x, True))", {}),
    ("Piecewise((x, x < 1), (x**2, x > 1))", {}),
    ("2*Piecewise((x, x < 1), (x**2, True))/(x*y)", {}),
    ("[True, S.false]", {}),
    ("True", {"auto_assert": "False"}),
    ("FiniteSet(1, 2)", {}),
    ("Interval(1, 2)", {}),
    ("Interval(1, oo)", {}),
    ("[0.0, 0.000000000000000003, 5.3, Float('1.5e30'), Float(2, 30)]", {}),
    ("Float('inf')", {}),
    ("x", {"symbol_table": "{x: int}"}),
    ("x", {"symbol_table": "{x: Callable[[int], int]}"}),
    ("Eq(x, 1) & Eq(y, 1.5) & Eq(z, x)", {}),
    ("Eq(x, y)", {"prefix_expressions": "['(set-logic QF_NRA)', x + 1]"}),
    ("Eq(x, y)", {"suffix_expressions": "['(check-sat)', Eq(y, 2)]"}),
    ("x + y", {"auto_declare": "False", "auto_assert": "False"}),
    ("Symbol('x-y') > 0", {}),
    ("Eq(x, y)", {"known_types": "{float: 'bad name'}"}),
    ("x", {}),
    ("sin(x)", {}),
    ("Eq(x, 1)", {}),
    ("And(x > 0, y < 2)", {}),
    ("pi*x", {}),
    ("Piecewise((x, x > 0), (0, True))", {}),
]


@pytest.mark.parametrize(("src", "kw"), CASES)
def test_smtlib_code_matches_sympy(src, kw):
    assert run(sympy_bela, src, **kw) == display_expected(__name__, run(sympy, src, **kw))


def test_errors_carry_the_same_message():
    for lib in (sympy_bela, sympy):
        x = lib.Symbol("x")
        with pytest.raises(ValueError, match="Predicate"):
            lib.smtlib_code(lib.Q.complex(x))
        with pytest.raises(
            TypeError, match="Unknown type of undefined function `f\\(x\\)`"
        ):
            lib.smtlib_code(lib.Function("f")(x))
        with pytest.raises(ValueError, match="One-sided intervals"):
            lib.smtlib_code(lib.Interval(1, lib.oo))


def printer_module(lib):
    return __import__(f"{lib.__name__}.printing.smtlib", fromlist=["SMTLibPrinter"])


@pytest.mark.parametrize("lib", [sympy_bela, sympy])
def test_printer_api(lib):
    m = printer_module(lib)
    x = lib.Symbol("x")
    p = m.SMTLibPrinter({"precision": 5}, {x: int})
    assert p.symbol_table == {x: int}
    assert p._precision == 5
    assert p._known_types[float] == "Real"
    assert p._is_legal_name("ab_1") and not p._is_legal_name("1a")


def outputs(lib):
    m = printer_module(lib)
    x, y = lib.symbols("x y")

    class Mine(m.SMTLibPrinter):
        def _print_Symbol(self, s):
            return "v_" + s.name

        def _print_Pow(self, e):
            return self._s_expr("^", e.args)

    p = m.SMTLibPrinter()
    mine = Mine()
    return [
        p.doprint(x + 2 * y),
        p.doprint(lib.pi),
        p._s_expr("f", ["s", x, lib.Rational(1, 2)]),
        p._print(5),
        p._print(2.5),
        mine.doprint(x**2 + lib.sin(y)),
        mine._print_Function(x + y),
    ]


def test_printer_methods_and_subclasses():
    assert outputs(sympy_bela) == outputs(sympy)


def custom_class(lib):
    from importlib import import_module

    Boolean = import_module(f"{lib.__name__}.logic.boolalg").Boolean

    class Box(Boolean):
        def _smtlib(self, printer):
            return printer._s_expr("box", [self.args[0], "k"])

    x, y = lib.symbols("x y")
    warns = []
    out = lib.smtlib_code([Box(x), lib.Eq(Box(y), y)], log_warn=warns.append)
    return out, sorted(warns)


def test_objects_print_themselves():
    assert custom_class(sympy_bela) == custom_class(sympy)


@pytest.mark.parametrize("uses_bound_symbol", [False, True])
def test_custom_quantifier_infers_bound_sort_without_declaring_it(uses_bound_symbol):
    from sympy_bela.logic.boolalg import Boolean

    class ForAll(Boolean):
        def __new__(cls, variable, predicate):
            obj = Boolean.__new__(cls)
            obj._args = (variable, predicate)
            obj.variable = variable
            obj.predicate = predicate
            return obj

        @property
        def free_symbols(self):
            return self.predicate.free_symbols - {self.variable}

        def _smtlib(self, printer):
            sort = printer._known_types[printer.symbol_table[self.variable]]
            return printer._s_expr(
                "forall", [f"(({self.variable} {sort}))", self.predicate]
            )

    x = sympy_bela.Symbol("x")
    body = x > 0 if uses_bound_symbol else sympy_bela.true
    text = "(> x 0)" if uses_bound_symbol else "true"
    warnings = []
    result = sympy_bela.smtlib_code(ForAll(x, body), log_warn=warnings.append)
    assert result == f"(assert (forall ((x Real)) {text}))"
    assert warnings == ["Could not infer type of `x`. Defaulting to float."]


def test_warning_exception_stops_before_flag_truth_tests():
    trace = []

    def warning(message):
        trace.append(message)
        raise LookupError("stop in warning")

    with pytest.raises(LookupError, match="stop in warning"):
        sympy_bela.smtlib_code(sympy_bela.Symbol("x") + 1, auto_declare=True, log_warn=warning)
    assert trace == ["Could not infer type of `x`. Defaulting to float."]


@pytest.mark.parametrize("callable_signature", [False, True])
def test_function_signature_requires_callable(callable_signature):
    from types import SimpleNamespace

    outcomes = []
    for lib in (sympy, sympy_bela):
        x = lib.Symbol("x")
        f = lib.Function("f")
        if callable_signature:

            def signature():
                pass
        else:
            signature = SimpleNamespace()
        signature.__args__ = (int, float)
        try:
            outcomes.append(lib.smtlib_code(f(x), symbol_table={f: signature}))
        except AssertionError:
            outcomes.append("AssertionError")
    assert outcomes[0] == outcomes[1]


def test_smtlib_settings_and_methods():
    p, q = printer_module(sympy_bela).SMTLibPrinter(), printer_module(sympy).SMTLibPrinter()
    for name in ("x", "x_1", "1x", "has space"):
        assert p._is_legal_name(name) == q._is_legal_name(name)
    assert p.doprint(sympy_bela.Symbol("x", integer=True)) == q.doprint(
        sympy.Symbol("x", integer=True)
    )
    # SymPy returns False here; bela rejects the non-string argument.
    with pytest.raises(TypeError):
        p._is_legal_name(None)
