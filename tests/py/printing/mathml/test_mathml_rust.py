"""``mathml`` (the Rust MathML printers) prints exactly as SymPy's: both
printers on handpicked expressions under each setting, the DOM nodes
``_print`` returns, subclasses and ``print_mathml``."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

ours_mod = importlib.import_module("sympy_bela.sympy.printing.mathml")
theirs_mod = importlib.import_module("sympy.printing.mathml")


def build(lib, src):
    x, y, z = lib.symbols("x y z")
    ns = public(lib)
    ns.update(
        x=x,
        y=y,
        z=z,
        n=lib.Symbol("n", integer=True),
        p=lib.Symbol("p", positive=True),
        A=lib.Symbol("A", commutative=False),
        f=lib.Function("f"),
        X=lib.MatrixSymbol("X", 2, 2),
    )
    return eval(src, ns)


EXPRS = [
    "x + y + z",
    "x - y",
    "-x",
    "x**5 - x**4 + x",
    "x**3 + x**2*y + 3*x*y**3 + y**4",
    "2*x*y",
    "-x/(y*z)",
    "(x + 1)*(y - 1)",
    "(x + 1)**-2",
    "1/(x + 1)",
    "x**-1",
    "x**Rational(1, 3)",
    "x**Rational(-1, 3)",
    "x**Rational(5, 2)",
    "x**Rational(-3, 2)",
    "sqrt(x + 1)",
    "x**(-p)",
    "x**y**z",
    "Rational(2, 5)",
    "-Rational(1, 2)",
    "Float('1.5')*x",
    "Float('1.5e30')",
    "Float('-2.5e-30')",
    "Float(1.0, 2)*x",
    "Symbol('alpha')",
    "Symbol('x_2^a')",
    "Symbol('x__2_b_c')",
    "Symbol('beta_1')",
    "Dummy('d')",
    "pi + E + I + oo + EulerGamma + GoldenRatio",
    "-oo",
    "zoo",
    "nan",
    "S.TribonacciConstant",
    "S.Catalan",
    "S.true",
    "S.false",
    "sin(x)",
    "asin(x) + acoth(y)",
    "log(x)",
    "exp(x)",
    "exp(1) + exp(2)",
    "f(x, y)",
    "Abs(x + 1)",
    "re(x + 1, evaluate=False)",
    "im(x)",
    "conjugate(x)",
    "factorial(x) + factorial2(n)",
    "binomial(x, y)",
    "floor(x) + ceiling(y)",
    "Min(x, 2, x**3)",
    "Max(x, y)",
    "gamma(x) + lowergamma(x, y) + zeta(x)",
    "polylog(x, y)",
    "lerchphi(1, 2, 3)",
    "LambertW(x)",
    "Heaviside(x)",
    "catalan(n) + bernoulli(n, x) + fibonacci(n)",
    "elliptic_f(x, y) + elliptic_e(x) + elliptic_pi(x, y, z)",
    "Ei(x) + expint(x, y)",
    "jacobi(n, x, y, z)",
    "gegenbauer(n, x, y) + chebyshevt(n, x) + hermite(n, x)",
    "assoc_legendre(n, x, y) + assoc_laguerre(n, x, y)",
    "SingularityFunction(x, 4, 5)",
    "Eq(x, 1)",
    "Ne(1, x)",
    "Ge(x, y) & Lt(x, 2)",
    "And(x, y)",
    "Or(Eq(x, y), x > 4)",
    "Xor(x, y)",
    "Implies(x, y)",
    "Equivalent(x, y)",
    "Not(x)",
    "Not(And(x, y))",
    "Derivative(sin(x), x)",
    "Derivative(f(x, y, z), x, z, x, z, z, y)",
    "Derivative(cos(x*y), x)",
    "Integral(x, (x, 0, 1))",
    "Integral(log(x), x)",
    "Integral(x*y, x, y)",
    "Integral(x*y*z*x, x, y, z, (x, 1, 2))",
    "Integral(x, (x, 1))",
    "Sum(x, (x, 1, 10))",
    "Sum(x + 1, (x, 1, n))",
    "Limit(sin(x)/x, x, 0)",
    "Lambda(x, x**2)",
    "Lambda((x, y), x*y)",
    "Tuple(0, x, Tuple(1, 2))",
    "Interval(0, x)",
    "Interval(0, 1, True, False)",
    "FiniteSet(x, 1, 3)",
    "Union(FiniteSet(x), Interval(2, 3), evaluate=False)",
    "Intersection(FiniteSet(x), FiniteSet(y), evaluate=False)",
    "Complement(FiniteSet(x), FiniteSet(y), evaluate=False)",
    "ProductSet(FiniteSet(x), FiniteSet(y))",
    "SymmetricDifference(FiniteSet(x), FiniteSet(y), evaluate=False)",
    "S.Reals",
    "S.Naturals0",
    "S.EmptySet",
    "S.UniversalSet",
    "Range(1, 51)",
    "Range(oo, -2, -2)",
    "Range(-oo, oo)",
    "Contains(x, Interval(0, 1))",
    "AccumBounds(1, 2)",
    "Piecewise((x, x <= 1), (x**2, True))",
    "ImmutableMatrix([[1, 2], [3, 4]])",
    "X.T + X**2",
    "Inverse(X)",
    "Adjoint(X + X)",
    "X*X",
    "HadamardProduct(X, X.T)",
    "Identity(3)",
    "ZeroMatrix(2, 2)",
    "X[0, 1]",
    "Determinant(ImmutableMatrix([[1, 2], [3, 4]]))",
    "A*x*A",
    "Basic(S(1), S(2))",
]


@pytest.mark.parametrize("printer", ["content", "presentation"])
@pytest.mark.parametrize("src", EXPRS)
def test_matches_sympy(src, printer):
    ours = sympy_bela.mathml(build(sympy_bela, src), printer=printer)
    theirs = sympy.mathml(build(sympy, src), printer=printer)
    assert ours == theirs


SETTINGS = [
    {"order": "lex"},
    {"order": "rev-lex"},
    {"order": "old"},
    {"fold_short_frac": True},
    {"fold_frac_powers": True},
    {"root_notation": False},
    {"ln_notation": True},
    {"mul_symbol": "dot"},
    {"mul_symbol": "times"},
    {"mul_symbol": "ldot"},
    {"mul_symbol": "*"},
    {"mat_delim": "("},
    {"mat_delim": ""},
    {"mat_symbol_style": "bold"},
    {"mul_symbol_mathml_numbers": "x"},
    {"disable_split_super_sub": True},
]

SETTING_EXPRS = [
    "x**3 + x**2*y + 3*x*y**3 + y**4",
    "x/3 + sin(x)/x",
    "x**Rational(5, 2) + x**Rational(1, 3)",
    "log(x)*Float('2.5e20')",
    "ImmutableMatrix([[1, x], [2, y]]) + X",
    "Symbol('x_2^a')",
]


@pytest.mark.parametrize("printer", ["content", "presentation"])
@pytest.mark.parametrize("settings", SETTINGS, ids=str)
@pytest.mark.parametrize("src", SETTING_EXPRS)
def test_settings_match_sympy(src, settings, printer):
    ours = sympy_bela.mathml(build(sympy_bela, src), printer=printer, **settings)
    theirs = sympy.mathml(build(sympy, src), printer=printer, **settings)
    assert ours == theirs


def test_python_objects():
    for obj in [None, (1, 2), {3, 1}, frozenset([2]), 5, True]:
        p, q = (
            ours_mod.MathMLPresentationPrinter(),
            theirs_mod.MathMLPresentationPrinter(),
        )
        assert p.doprint(obj) == q.doprint(obj)
    for printer in ("content", "presentation"):
        m1 = sympy_bela.mathml(sympy_bela.Matrix([[1, 2], [3, 4]]), printer=printer)
        m2 = sympy.mathml(sympy.Matrix([[1, 2], [3, 4]]), printer=printer)
        assert m1 == m2
    c1 = ours_mod.MathMLContentPrinter().doprint([2, sympy_bela.Integer(1)])
    c2 = theirs_mod.MathMLContentPrinter().doprint([2, sympy.Integer(1)])
    assert c1 == c2


@pytest.mark.parametrize("presentation", [False, True])
@pytest.mark.parametrize("kind", ["int", "list", "tuple", "set", "frozenset", "matrix"])
def test_python_objects_with_symbols(presentation, kind):
    name = "MathMLPresentationPrinter" if presentation else "MathMLContentPrinter"
    results = []
    for lib, mod in ((sympy, theirs_mod), (sympy_bela, ours_mod)):
        x = lib.Symbol("x")
        obj = {
            "int": 3,
            "list": [x, 2],
            "tuple": (x, 2),
            "set": {x, 2},
            "frozenset": frozenset({x, 2}),
            "matrix": lib.Matrix([[x, 2], [3, 4]]),
        }[kind]
        try:
            results.append(("value", getattr(mod, name)().doprint(obj)))
        except Exception as error:  # noqa: BLE001 - exception parity is behaviour too
            results.append((type(error).__name__, str(error)))
    assert results[0] == results[1]


@pytest.mark.parametrize("src", ["x**2 + 1", "Symbol('alpha_1')", "2*x/y"])
def test_dom_nodes(src):
    for ours, theirs in [
        (ours_mod.MathMLContentPrinter(), theirs_mod.MathMLContentPrinter()),
        (ours_mod.MathMLPresentationPrinter(), theirs_mod.MathMLPresentationPrinter()),
    ]:
        a = ours._print(build(sympy_bela, src))
        b = theirs._print(build(sympy, src))
        assert a.toxml() == b.toxml()
        assert a.toprettyxml() == b.toprettyxml()
        assert [c.nodeName for c in a.childNodes] == [c.nodeName for c in b.childNodes]


def test_subclass_methods():
    class P(ours_mod.MathMLPresentationPrinter):
        def _print_Symbol(self, sym, style="plain"):
            x = self.dom.createElement("ms")
            x.appendChild(self.dom.createTextNode(sym.name.upper()))
            return x

        def _print_sin(self, e):
            return self.parenthesize(e.args[0], 0)

    x = sympy_bela.Symbol("x")
    assert (
        P().doprint(x + sympy_bela.sin(x)) == "<mrow><ms>X</ms><mo>+</mo><ms>X</ms></mrow>"
    )
    assert (
        P()._print_Add(x + 1).toxml() == "<mrow><ms>X</ms><mo>+</mo><mn>1</mn></mrow>"
    )


def test_errors():
    x = sympy_bela.Symbol("x")
    with pytest.raises(TypeError):
        sympy_bela.mathml(
            2 * x * x**0 * sympy_bela.Symbol("y"), printer="presentation", mul_symbol=1
        )


def test_print_mathml(capsys):
    x = sympy_bela.Symbol("x")
    sympy_bela.print_mathml(x + 1)
    ours = capsys.readouterr().out
    sympy.print_mathml(sympy.Symbol("x") + 1)
    assert ours == capsys.readouterr().out
    sympy_bela.print_mathml(x**2 / 3, printer="presentation")
    ours = capsys.readouterr().out
    sympy.print_mathml(sympy.Symbol("x") ** 2 / 3, printer="presentation")
    assert ours == capsys.readouterr().out
