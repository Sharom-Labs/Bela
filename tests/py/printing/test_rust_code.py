"""The Rust code printer (``rust_code``, ``RustCodePrinter``) against
SymPy's: the same code, or the same exception, for the casts between
integers and floats, the method-call functions, the settings, Indexed
loops and matrices."""

from importlib import import_module

import code_printer_adoptions
import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def sub(M, name):
    return import_module(f"{M.__name__}.{name}")


def rust_code(M):
    return sub(M, "printing.codeprinter").rust_code


def _cases(M):
    x, y, z = M.symbols("x y z", integer=False, real=True)
    k, m, n = M.symbols("k m n", integer=True)
    a = M.Symbol("a")
    f = M.Function("f")
    g = sub(M, "utilities.lambdify").implemented_function("g", M.Lambda(a, 2 * a))
    A, X, Y = M.IndexedBase("A"), M.IndexedBase("X"), M.IndexedBase("Y")
    i, j = M.Idx("i", m), M.Idx("j", n)
    cond = [(lambda b_, e: e.is_integer, "dpowi", 1), (lambda b_, e: True, "pow", 4)]
    absf = {"Abs": [(lambda v: v.is_integer, "iabs", 2), (lambda v: False, "fabs", 4)]}
    return {
        # casts in products, sums and comparisons
        "mul-int-float": (n * x, {}),
        "mul-neg": (-n * x * y, {}),
        "mul-rational": (M.Rational(-3, 7) * x * n, {}),
        "mul-sum": ((x + y) * z, {}),
        "mul-numbers": (M.sqrt(2) * x / 3, {}),
        "mul-recip": (x / (n * (y + 1)), {}),
        "mul-symbolic": (x / a, {}),
        "add-int-float": (x + n + 1, {}),
        "add-number-symbols": (x - M.pi + M.Rational(95, 8), {}),
        "add-recip": (x + 1 / n + 1 / k + 2, {}),
        "add-one-minus": (1 - x, {}),
        "add-complex": (x + 2 * M.I + 3, {}),
        "rel-cast": (M.Lt(n, x), {}),
        "rel-int": (M.Ge(n, k), {}),
        "rel-eq": (M.Eq(x + 1, n, evaluate=False), {}),
        # functions and powers
        "pow-int-base": (3**x, {}),
        "pow-two": (2**x + 2**n, {}),
        "pow-styles": (
            x**-1 + x**0.5 + x ** (-M.S.Half) + x ** M.Rational(1, 3) + x**n,
            {},
        ),
        "pow-float-exp": (x**2.5 + M.pi**-1, {}),
        "pow-symbolic-base": (n**x, {}),
        "pow-recursion": (x * (-2) ** M.Rational(1, 3), {}),
        "caller-number": (M.sin(2) + M.cos(M.Float("2.5"), evaluate=False), {}),
        "caller-rational": (M.sin(M.Rational(1, 2)), {}),
        "caller-symbol-constant": (M.sin(M.GoldenRatio), {}),
        "caller-args": (M.sin(x + y) * M.atan2(x, y), {}),
        "functions": (M.Abs(x) + M.log(x) + M.exp(x + 1) + M.tanh(x), {}),
        "floor-ceiling": (M.floor(x) + M.ceiling(y) + M.floor(n), {}),
        "mod": (M.Mod(x, 3) + M.Mod(n, k), {}),
        "rewrites": (M.coth(x) + M.Max(x, y), {}),
        "unknown": (f(x), {}),
        "unknown-unstrict": (f(x) + M.gamma(x), {"strict": False}),
        "implemented": (g(x) + 1, {}),
        "sign": (M.sign(x) * y + M.sign(x + y), {}),
        "constants": (M.E + M.pi + x, {}),
        "infinities": (M.Piecewise((M.oo, x > 0), (-M.oo, x < 0), (M.nan, True)), {}),
        "number-symbols": (2 * M.GoldenRatio + M.Catalan * x + M.EulerGamma, {}),
        "booleans": ((k & m) | ~n, {}),
        "true": (M.true, {}),
        # settings
        "dereference": (x + y + M.sin(z) + z, {"dereference": [z]}),
        "reserved": (M.sin(M.Symbol("if")) + M.Symbol("fn"), {}),
        "reserved-suffix": (M.Symbol("match"), {"reserved_word_suffix": "_r"}),
        "reserved-error": (M.Symbol("loop"), {"error_on_reserved": True}),
        "user-name": (M.ceiling(x) + M.sin(x), {"user_functions": {"sin": "mysin"}}),
        "user-styles": (x**3 + x**3.5, {"user_functions": {"Pow": cond}}),
        "user-abs": (M.Abs(x) + M.Abs(n), {"user_functions": absf}),
        "precision": (M.pi * x + M.GoldenRatio, {"precision": 5}),
        "inline-constants": (M.GoldenRatio * x, {"inline": True}),
        "not-human": (M.GoldenRatio * x + f(x), {"human": False, "strict": False}),
        "bad-setting": (x, {"method": "garbage"}),
        # Piecewise and ITE
        "piecewise": (M.Piecewise((x, x < 1), (x + 1, x < 5), (n, True)), {}),
        "piecewise-inline": (
            2 * M.Piecewise((x, x < 1), (2, True)) - 4,
            {"inline": True},
        ),
        "piecewise-assign": (M.Piecewise((x, x < 1), (2, True)), {"assign_to": "r"}),
        "piecewise-no-default": (M.Piecewise((x, x < 1), (y, x > 2)), {}),
        "ite": (M.ITE(k < 1, m, n), {}),
        # assignments, Indexed and loops
        "assign": (M.sin(x) * n, {"assign_to": "out"}),
        "indexed": (A[i, j] + X[j], {}),
        "indexed-shape": (M.IndexedBase("B", shape=(n, m, 3))[i, j, 2], {}),
        "loop-copy": (X[i], {"assign_to": Y[i]}),
        "loop-contract": (A[i, j] * X[j], {"assign_to": Y[i]}),
        "loop-terms": (A[i, j] * X[j] + X[i], {"assign_to": Y[i]}),
        "loop-no-contract": (A[i, j] * X[j], {"assign_to": Y[i], "contract": False}),
        "loop-function": (g(X[i]), {"assign_to": X[i]}),
        "loop-mismatch": (X[j], {"assign_to": Y[i]}),
        # matrices
        "matrix-column": (M.Matrix([x, n, M.Piecewise((x, x > 0), (y, True))]), {}),
        "matrix-row": (M.Matrix([[1, 2, 3]]), {}),
        "matrix-assign": (M.Matrix([x, 1]), {"assign_to": M.MatrixSymbol("Q", 2, 1)}),
        "matrix-element": (M.MatrixSymbol("a", 2, 3)[1, 2] * x, {}),
    }


def _run(M, case):
    e, kw = _cases(M)[case]
    value = _call(lambda: rust_code(M)(e, **kw))
    return code_printer_adoptions.expected_rust(case, value) if M is sympy else value


def _call(f):
    """The result (a `human=False` tuple with its sets as sorted strings),
    or the exception."""
    try:
        r = f()
    except Exception as ex:  # noqa: BLE001 - compared with SymPy's
        return type(ex).__name__, str(ex).replace("sympy.", "")
    if isinstance(r, tuple):
        return tuple(sorted(map(str, x)) if isinstance(x, set) else x for x in r)
    return r


@pytest.mark.parametrize("case", list(_cases(sympy)))
def test_same_code(case):
    if case == "pow-symbolic-base":
        # SymPy takes the symbol for a number.
        assert _run(sympy, case) == ("TypeError", "cannot create mpf from n")
        assert _run(sympy_bela, case) == "(n as f64).powf(x)"
        return
    assert _run(sympy_bela, case) == _run(sympy, case)


def test_printer_class():
    def run(M):
        rust = sub(M, "printing.rust")
        p = rust.RustCodePrinter({"dereference": [M.Symbol("z")]})
        x = M.Symbol("x", real=True)
        return (
            p.language,
            p.printmethod,
            sorted(p.known_functions),
            sorted(p.reserved_words),
            _call(lambda: p.doprint(M.floor(x) + M.Symbol("z"))),
            p.doprint(M.Abs(x) + M.Symbol("z")),
            str(p._rewrite_known_functions(M.Mod(x, 3) + M.floor(x))),
            p.indent_code("if (x) {\nx\n} else {\ny\n}"),
            p.indent_code(["{", "a", "}"]),
            p._print_Pow(x**3),
        )

    assert run(sympy_bela) == run(sympy)


def test_float_floor():
    def run(M):
        rust = sub(M, "printing.rust")
        x = M.Symbol("x", real=True)
        out = []
        for cls, base in ((rust.float_floor, M.floor), (rust.float_ceiling, M.ceiling)):
            e = cls(x)
            out.append(
                (
                    str(e),
                    isinstance(e, base),
                    e.is_integer,
                    e.is_real,
                    e.func(*e.args) == e,
                    str(cls(M.Float("2.5"))),
                    str(cls(x + 1)),
                )
            )
        return out

    assert run(sympy_bela) == run(sympy)


def test_rust_builtin_conditions_use_the_table():
    from sympy_bela.sympy import Integer, Symbol
    from sympy_bela.sympy.printing.rust import RustCodePrinter

    printer = RustCodePrinter()
    condition = printer.known_functions["Pow"][0][0]
    x = Symbol("x")
    assert condition(x, Integer(-1)) is True
    assert condition(x, Integer(2)) is False
