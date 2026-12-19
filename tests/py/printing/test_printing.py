"""``latex`` and ``pretty`` print exactly as SymPy's (the printers are
vendored from SymPy; this checks bela gives them what they expect)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.printing.numpy import NumPyPrinter
from just.benchmarks.speed_counters import delta, reader, stamp
from module_namespace import public

CASES = [
    "x**2+1",
    "x/y",
    "sin(x)**2",
    "sqrt(x)",
    "Rational(1,3)*x",
    "exp(x)",
    "pi*I",
    "Float(1.5)*x",
    "x < 1",
    "Eq(x, y)",
    "x & y",
    "Derivative(sin(x), x)",
    "log(x)",
    "asin(x)",
    "Abs(x)",
    "Symbol('alpha_1')",
    "oo",
    "2*x**-3",
    "(x+1)**Rational(2,3)",
    "f(x)",
    "f(x).diff(x, 2)",
    "-x - y",
    "x*y/(z + 1)",
    "1/(x*y)",
    "Symbol('x_10^2')",
    "Float('1.5e-20')",
    "Float(2)",
    "x**y**z",
    "(x**y)**z",
    "exp(-x)",
    "atan2(y, x)",
    "conjugate(x)",
    "re(x)",
    "im(x)",
    "sign(x)",
    "arg(x)",
    "x**(-Rational(1,2))",
    "sqrt(2)/2",
    "Subs(f(x).diff(x), x, 0)",
    "Tuple(x, y)",
    "~x",
    "x | y",
    "Xor(x, y)",
    "Implies(x, y)",
    "Ne(x, y)",
    "x >= y",
    "-oo",
    "zoo",
    "nan",
    "EulerGamma",
    "GoldenRatio",
    "Catalan",
    "sinh(x)/cosh(y)",
    "acoth(x)",
    "2*sin(x)*cos(y)",
    "Symbol('theta')**2",
    "I*x",
    "-I*x/2",
    "Rational(-3, 4)*x",
    "x**2*y**3/z**4",
    "(x + 1)/(x - 1) + sqrt(x/y)",
]


def build(lib, src):
    x, y, z = lib.symbols("x y z")
    ns = public(lib)
    ns.update(x=x, y=y, z=z, f=lib.Function("f"))
    return eval(src, ns)


@pytest.mark.parametrize("src", CASES)
def test_latex(src):
    assert sympy_bela.latex(build(sympy_bela, src)) == sympy.latex(build(sympy, src))


@pytest.mark.parametrize("src", CASES)
@pytest.mark.parametrize("unicode", [True, False])
def test_pretty(src, unicode):
    ours = sympy_bela.pretty(build(sympy_bela, src), use_unicode=unicode)
    assert ours == sympy.pretty(build(sympy, src), use_unicode=unicode)


@pytest.mark.slow
@pytest.mark.parametrize("printer", ["str", "repr", "sstr", "srepr", "latex", "pretty", "numpy"])
def test_printing_wide_float_sums_scales_with_output(printer):
    display = {"str": str, "repr": repr, "numpy": NumPyPrinter().doprint}.get(printer)
    if display is None:
        display = getattr(sympy_bela, printer)
    read = reader()
    if read()[0] is None:
        pytest.skip("retired-instruction counter unavailable")
    symbols = sympy_bela.symbols("x:2048")
    terms = [sympy_bela.Float("1.2345") * x for x in symbols]
    display(sympy_bela.Add(*terms[:2]))

    def instructions(n):
        expr = sympy_bela.Add(*terms[:n])
        counts = []
        for _ in range(2):
            start = stamp(read)
            display(expr)
            counts.append(delta(start, read)["instructions"])
        return min(counts)

    small, large = instructions(512), instructions(2048)
    assert large <= 6 * small, (small, large)
