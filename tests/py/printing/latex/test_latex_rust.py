"""``latex`` (the Rust LaTeX printer) prints exactly as SymPy's: handpicked
expressions under each setting, and random expressions."""

import importlib
import json
import random
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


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
        B=lib.Symbol("B", commutative=False),
        f=lib.Function("f"),
        g=lib.Function("g"),
    )
    ns["Str"] = importlib.import_module(lib.__name__ + ".core.symbol").Str
    return eval(src, ns)


# Only PR #28696's reciprocal-format consequences are adopted here. Other
# master printer changes remain deferred; every old value fails closed.
NEGATIVE_POWER_ADOPTIONS = json.loads(
    (Path(__file__).parent / "data/negative_power_master.json").read_text()
)


def check(src, references, **settings):
    ours = sympy_bela.latex(build(sympy_bela, src), **settings)
    theirs = references[src, tuple(sorted(settings.items()))]
    key = json.dumps([src, settings], sort_keys=True)
    if key in NEGATIVE_POWER_ADOPTIONS:
        reviewed = NEGATIVE_POWER_ADOPTIONS[key]
        assert theirs == reviewed["1.14"]
        theirs = reviewed["master"]
    assert ours == theirs, src


EXPRS = [
    # arithmetic
    "x + y + z",
    "x - y",
    "-x",
    "-x - 2*y",
    "2*x*y",
    "x*y**2/z",
    "-x/(y*z)",
    "(x + 1)*(y - 1)",
    "(x + 1)**2",
    "(x + 1)**-2",
    "1/(x + 1)",
    "x**-1",
    "x**Rational(1, 3)",
    "x**Rational(-1, 3)",
    "x**Rational(2, 3)",
    "x**Rational(-3, 2)",
    "sqrt(x + 1)",
    "1/sqrt(x)",
    "x**y**z",
    "(x**y)**z",
    "2**x",
    "Rational(1, 2)**x",
    "Float('1.5')**x",
    "Float('1.5e30')*x",
    "Float('-2.5e-30')",
    "Float('0.1', 30)",
    "3*Rational(1, 2)*x",
    "Mul(2, 3, evaluate=False)",
    "Mul(x, 2, evaluate=False)",
    "Mul(1, x, evaluate=False)",
    "Mul(Rational(1, 2), x, y, evaluate=False)",
    "Pow(x, -1, evaluate=False)",
    "Pow(Rational(1, 2), -1, evaluate=False)",
    "Pow(Rational(1, 2), -3, evaluate=False)",
    "Pow(1, -x, evaluate=False)",
    "Add(x, -y, evaluate=False)",
    "2*x/(3*y)",
    "-Rational(3, 4)*x**2",
    "x*Rational(5, 7)/y",
    "A*B",
    "A*B/x",
    "x*A*B**2",
    "(A*B)**2",
    "I*x",
    "-I*x/2",
    "E**x",
    "exp(x)",
    "exp(-x)",
    "exp(x)**2",
    "exp(1/x)",
    "pi*x",
    "oo*x",
    "-oo",
    "zoo",
    "nan",
    "EulerGamma + Catalan + GoldenRatio + TribonacciConstant",
    "x*y*z*(x + y)",
    "2*3**x",
    "2*Rational(1, 2)**x",
    "x**2*y**3/z**4",
    "(x + y)/(x - y)",
    "1/(x*y*z)",
    "Mod(x, y)",
    "x*Mod(x, y)",
    "Mod(x, y) + 1",
    "Mod(x, y)**2",
    # functions
    "sin(x)",
    "sin(x)**2",
    "sin(x**2)",
    "sin(x)**-1",
    "cos(x + y)",
    "tan(2*x)",
    "asin(x)",
    "asin(x)**2",
    "acosh(x)",
    "acot(x)",
    "atan2(y, x)",
    "log(x)",
    "log(x)**2",
    "log(x, 2)",
    "Abs(x)",
    "Abs(x)**2",
    "re(x)",
    "im(x)**2",
    "re(x + y)",
    "conjugate(x)",
    "conjugate(x)**2",
    "arg(x)",
    "sign(x)",
    "floor(x)",
    "ceiling(x)**2",
    "frac(x)",
    "frac(x)**2",
    "factorial(x)",
    "factorial(x + 1)",
    "factorial2(x)",
    "factorial(x)**2",
    "binomial(x, y)",
    "binomial(x, y)**2",
    "RisingFactorial(x, y)",
    "FallingFactorial(x, y)**2",
    "gamma(x)",
    "gamma(x)**2",
    "loggamma(x)",
    "polygamma(n, x)",
    "zeta(x)",
    "zeta(x, y)",
    "zeta(x)**2",
    "beta(x, y)",
    "beta(x**2, y)",
    "catalan(n)",
    "harmonic(n)",
    "jacobi(n, x, y, z)",
    "gegenbauer(n, x, y)",
    "chebyshevt(n, x)",
    "chebyshevu(n, x)**2",
    "legendre(n, x)",
    "assoc_legendre(n, x, y)",
    "hermite(n, x)",
    "laguerre(n, x)",
    "assoc_laguerre(n, x, y)",
    "Heaviside(x)",
    "Heaviside(x, 1)",
    "Heaviside(x)**2",
    "DiracDelta(x)",
    "DiracDelta(x, 2)",
    "DiracDelta(x)**2",
    "Max(x, y)",
    "Min(x, y, z)**2",
    "f(x)",
    "f(x, y)",
    "f(x)**2",
    "g(x)*f(y)",
    "Function('alpha')(x)",
    "Function('f_1')(x)",
    "Function('foo')(x)",
    "Function('foo_bar')(x)",
    "Function('foo^2')(x)",
    "Function('gamma')(x)",
    "sin(f(x))",
    "fibonacci(n)",
    "fibonacci(n, x)",
    "lucas(n)",
    "tribonacci(n)",
    "bernoulli(n)",
    "bernoulli(n, x)",
    "bell(n)",
    "bell(n, x)",
    "euler(n)",
    "euler(n, x)",
    "genocchi(n)",
    "Piecewise((x, x > 0), (y, True))",
    "Piecewise((x, x > 0), (y, x < -1))",
    "x*Piecewise((x, x > 0), (y, True))",
    # relations and logic
    "Eq(x, y)",
    "Ne(x, y)",
    "x < y",
    "x <= y",
    "x > y",
    "x >= y",
    "And(x > 0, y < 1)",
    "x & y",
    "x | y",
    "~x",
    "~(x & y)",
    "Xor(x, y)",
    "Implies(x, y)",
    "Equivalent(x, y)",
    "~Implies(x, y)",
    "~Equivalent(x, y)",
    "Nand(x, y)",
    "ITE(x, y, z)",
    "x & (y | z)",
    "S.true",
    "S.false",
    # sets
    "S.Reals",
    "S.Integers",
    "S.Naturals",
    "S.Naturals0",
    "S.Rationals",
    "S.Complexes",
    "S.EmptySet",
    "S.UniversalSet",
    "Interval(0, 1)",
    "Interval.open(0, 1)",
    "Interval.Lopen(x, y)",
    "Interval(0, oo)",
    "FiniteSet(1, 2, x)",
    "Union(Interval(0, 1), Interval(2, 3))",
    "Intersection(Interval(0, x), Interval(y, 3))",
    "Complement(S.Reals, FiniteSet(1))",
    "SymmetricDifference(Interval(0, 2), Interval(1, 3))",
    "ProductSet(Interval(0, 1), Interval(0, 1))",
    "ProductSet(Interval(0, 1), FiniteSet(2))",
    "Range(10)",
    "Range(1, 3)",
    "Range(0, oo, 2)",
    "Range(-oo, 0)",
    "Range(n)",
    "Range(n, 10, 2)",
    "Contains(x, S.Reals)",
    "ConditionSet(x, x > 0, S.Reals)",
    "ConditionSet(x, Eq(x**2, 1), S.UniversalSet)",
    # containers and calculus
    "Tuple(x, y)",
    "Tuple(x)",
    "(x, y)",
    "[x, y]",
    "{x: 1, y: 2}",
    "{x, y}",
    "Derivative(f(x), x)",
    "Derivative(f(x), x, 2)",
    "Derivative(f(x, y), x, y)",
    "Derivative(-f(x), x)",
    "Derivative(x*y, x)",
    "Derivative(f(x)**2, x, n)",
    "Subs(f(x), x, 0)",
    "Subs(f(x, y), (x, y), (0, 1))",
    "Limit(f(x), x, 0)",
    "Limit(f(x), x, oo)",
    "Limit(f(x), x, 0, '-')",
    "Limit(x + f(x), x, 0, '+-')",
    "Sum(x**n, (n, 0, oo))",
    "Sum(x + n, (n, 0, 10))",
    "Sum(x, (x, 1, y), (y, 1, 2))",
    "Product(n, (n, 1, x))",
    "Product(x + n, (n, 1, 2))",
    "2*Sum(x, (x, 1, y))",
    "Sum(x, (x, 1, y))*y",
    "O(x)",
    "O(x**2, (x, oo))",
    "O(x*y, x, y)",
    "x + O(x**2)",
    "Integral(f(x), x)",
    "Integral(f(x, y), x, y)",
    "Integral(f(x), (x, 0, 1))",
    "Integral(f(x), (x, y))",
    "Integral(f(x, y), (x, 0, 1), (y, 0, 2))",
    "Integral(f(x), x, x, x, x, x)",
    "Integral(-f(x), x)",
    "2*Integral(x, x)/3",
    "Integral(x + y, x)*y",
    "Q.positive",
    "Q.positive(x)",
    "Q.prime(x + 1)",
    "AccumBounds(1, 2)",
    "Quaternion(1, 2, 3, 4)",
    "Quaternion(x, -y, x + y, 4)",
    "Lambda(x, x**2)",
    "Lambda((x, y), x + y)",
    "Matrix([[x, 1], [y, 2]])",
    "Matrix([[1, 2, 3]])",
    "Matrix(1, 12, list(range(12)))",
    "ImmutableMatrix([[x]])",
    "Poly(x**2 + 2*x*y - 1, x, y)",
    "Poly(x**2 + y*x - 1, x)",
    "Poly(-x**3 + 1, x)",
    "Poly(x, x, domain='QQ')",
    "Symbol('alpha')",
    "Symbol('Alpha')",
    "Symbol('omicron')",
    "Symbol('lamda')",
    "Symbol('x_1')",
    "Symbol('x^2')",
    "Symbol('x_1^2')",
    "Symbol('xhat')",
    "Symbol('alphadothat')",
    "Symbol('xbold')",
    "Symbol('xprime')**2",
    "Symbol('x_a_b')",
    "Symbol('x__2')",
    "Symbol('x12')",
    "Symbol('hbar')",
    "Symbol('aleph_0')",
    "Symbol('x^2')**3",
    "Symbol('{x}')",
    "Symbol('mathring')",
    "Dummy('x')",
    "Str('abc')",
    "Dict({x: 1})",
    "1",
    "-1",
    "Rational(-1, 2)",
    "Float(2)",
    "int(5)",
    "True",
    "None",
    "'hi % there'",
    "1.5",
    "sin",
    "Function('f')",
    "gamma",
    "Matrix([[x]])*2",
]

SETTINGS = [
    {},
    {"mode": "inline"},
    {"mode": "equation"},
    {"mode": "equation*"},
    {"mode": "equation", "itex": True},
    {"fold_frac_powers": True},
    {"fold_func_brackets": True},
    {"fold_short_frac": True},
    {"inv_trig_style": "full"},
    {"inv_trig_style": "power"},
    {"itex": True},
    {"ln_notation": True},
    {"long_frac_ratio": 0},
    {"long_frac_ratio": 2},
    {"mat_delim": "("},
    {"mat_delim": ""},
    {"mat_str": "array"},
    {"mul_symbol": "dot"},
    {"mul_symbol": "times"},
    {"mul_symbol": "ldot"},
    {"mul_symbol": r"\,"},
    {"order": "lex"},
    {"order": "rev-lex"},
    {"order": "old"},
    {"order": "none"},
    {"root_notation": False},
    {"imaginary_unit": "j"},
    {"imaginary_unit": "ri"},
    {"gothic_re_im": True},
    {"decimal_separator": "comma"},
    {"parenthesize_super": False},
    {"full_prec": True},
    {"min": -2, "max": 2},
    {"diff_operator": "rd"},
    {"disable_split_super_sub": True},
]


@pytest.fixture(scope="module")
def latex_references(stored_reference_store, request):
    settings_sets = [{}, *SETTINGS]
    answers = stored_reference_store.expected(
        "SymPy LaTeX for the handpicked expressions under each printer setting",
        {"expressions": EXPRS, "settings": settings_sets},
        lambda: [
            sympy.latex(build(sympy, src), **settings)
            for settings in settings_sets
            for src in EXPRS
        ],
        test=request.node.nodeid,
    )
    keys = (
        (src, tuple(sorted(settings.items())))
        for settings in settings_sets
        for src in EXPRS
    )
    return dict(zip(keys, answers, strict=True))


@pytest.mark.parametrize("src", EXPRS)
def test_default(src, latex_references):
    check(src, latex_references)


@pytest.mark.parametrize("settings", SETTINGS, ids=repr)
def test_settings(settings, latex_references):
    for src in EXPRS:
        check(src, latex_references, **settings)


def test_symbol_names():
    for src in ["x**2 + y", "f(x)*y", "Derivative(f(x), x)"]:
        x = (sympy_bela.Symbol("x"), sympy.Symbol("x"))
        ours = sympy_bela.latex(build(sympy_bela, src), symbol_names={x[0]: "x_i"})
        assert ours == sympy.latex(build(sympy, src), symbol_names={x[1]: "x_i"})


def test_printer_subclass():
    def make(lib):
        base = importlib.import_module(lib.__name__ + ".printing.latex").LatexPrinter

        class P(base):
            def _print_Symbol(self, e, style="plain"):
                return "S" + super()._print_Symbol(e)

            def _print_sin(self, e, exp=None):
                tex = f"SIN({self._print(e.args[0])})"
                return tex if exp is None else tex + f"^{{{exp}}}"

        return P

    for src in ["x + y**2", "sin(x)**2 + f(x)", "Matrix([[x, sin(y)]])"]:
        ours = make(sympy_bela)().doprint(build(sympy_bela, src))
        assert ours == make(sympy)().doprint(build(sympy, src))


def test_latex_hook():
    def make(lib):
        class E(lib.Expr):
            def _latex(self, printer, exp=None):
                s = rf"\mathcal{{E}}({printer._print(self.args[0])})"
                return s if exp is None else s + f"^{{{exp}}}"

        return E

    for build_expr in [
        lambda E, x: E(x),
        lambda E, x: E(x) + x**2,
        lambda E, x: [E(x), 2],
    ]:
        ours = sympy_bela.latex(build_expr(make(sympy_bela), sympy_bela.Symbol("x")))
        assert ours == sympy.latex(build_expr(make(sympy), sympy.Symbol("x")))


def test_constants_beside_python_classes():
    """Named constants next to a Python class (with or without `_latex`)
    print by their own `_latex`, not `_print_Basic`."""

    def run(lib):
        class E(lib.Expr):
            def _latex(self, printer, exp=None):
                return rf"\mathcal{{E}}({printer._print(self.args[0])})"

        class F(lib.Expr):
            is_commutative = False

        hbar = importlib.import_module(lib.__name__ + ".physics.quantum").hbar
        ket = importlib.import_module(lib.__name__ + ".physics.quantum").Ket
        return [
            lib.latex(e)
            for e in [
                lib.I * E(lib.pi),
                lib.I * hbar,
                ket(lib.pi) + ket(lib.E),
                lib.EulerGamma * lib.GoldenRatio * F() + lib.oo * E(lib.Catalan),
                lib.S.NaN * F(lib.TribonacciConstant) + lib.zoo * F(),
            ]
        ]

    assert run(sympy_bela) == run(sympy)


def test_multiline():
    src = "sin(alpha*y) + exp(I*alpha) - cos(log(y))"
    for args in [(1, "align*"), (2, "eqnarray"), (3, "IEEEeqnarray")]:
        for dots in (False, True):
            ours = sympy_bela.multiline_latex(
                sympy_bela.Symbol("x"),
                build(sympy_bela, src.replace("alpha", "Symbol('alpha')")),
                *args,
                use_dots=dots,
            )
            theirs = sympy.multiline_latex(
                sympy.Symbol("x"),
                build(sympy, src.replace("alpha", "Symbol('alpha')")),
                *args,
                use_dots=dots,
            )
            assert ours == theirs
    for environment in ("align*", "eqnarray", "IEEEeqnarray"):
        outputs = []
        for lib in (sympy, sympy_bela):
            x = lib.Symbol("x")
            outputs.append(
                lib.multiline_latex(x, x**3 + x**2 + x, 2, environment, True)
            )
        assert outputs[0] == outputs[1]


def random_expr(rng, depth):
    """A random expression's source."""
    leaves = [
        "x",
        "y",
        "z",
        "n",
        "p",
        "1",
        "2",
        "-1",
        "-3",
        "Rational(1, 2)",
        "Rational(-2, 3)",
        "pi",
        "I",
        "Float('2.5')",
        "oo",
        "E",
    ]
    if depth == 0 or rng.random() < 0.25:
        return rng.choice(leaves)
    a = random_expr(rng, depth - 1)
    b = random_expr(rng, depth - 1)
    form = rng.choice(
        [
            "({a}) + ({b})",
            "({a}) - ({b})",
            "({a})*({b})",
            "({a})/({b})",
            "({a})**({b})",
            "({a})**2",
            "({a})**Rational(1, 2)",
            "({a})**Rational(-1, 3)",
            "sin({a})",
            "exp({a})",
            "log({a})",
            "Abs({a})",
            "f({a})",
            "factorial({a})",
            "Mul({a}, {b}, evaluate=False)",
            "Pow({a}, {b}, evaluate=False)",
            "Add({a}, {b}, evaluate=False)",
            "conjugate({a})",
            "Max({a}, {b})",
            "floor({a})",
            "binomial({a}, {b})",
            "atan({a})",
            "-({a})",
        ]
    )
    return form.format(a=a, b=b)


@pytest.mark.slow  # full comparison of 1,000 generated expression trees
@pytest.mark.parametrize("seed", range(40))
def test_random(seed):
    rng = random.Random(seed)
    for _ in range(25):
        src = random_expr(rng, 3)
        try:
            theirs = build(sympy, src)
            default_latex = sympy.latex(theirs)
            e = build(sympy_bela, src)
        except Exception:  # noqa: BLE001, S112 (an expression one side can't build)
            continue
        if str(e) != str(theirs):
            continue  # built differently (an evaluation difference)
        settings = rng.choice(SETTINGS)
        assert sympy_bela.latex(e, **settings) == sympy.latex(theirs, **settings), (
            src,
            settings,
        )
        assert sympy_bela.latex(e) == default_latex, src


MODULE_CASES = [
    ("vector", "N.i"),
    ("vector", "3*N.i + x*N.j"),
    ("vector", "N.i - N.k"),
    # SymPy prints the systems in the order the vector was built in, which
    # a bela node doesn't keep (it uses the systems' order): M first here.
    ("vector", "2*M.i + (x + 1)*N.j - N.k"),
    ("vector", "Vector.zero"),
    ("vector", "N.x*N.i"),
    ("vector", "Cross(N.i, N.j)"),
    ("vector", "Dot(N.i, x*N.j)"),
    ("vector", "Curl(N.x*N.j)"),
    ("vector", "Divergence(N.x*N.j)"),
    ("vector", "Gradient(N.x*N.y)"),
    ("vector", "Laplacian(N.x)"),
    ("vector", "N.i.outer(N.j)"),
    ("diffgeom", "R2"),
    ("diffgeom", "R2_origin"),
    ("diffgeom", "R2_r"),
    ("diffgeom", "R2.x"),
    ("diffgeom", "R2.x**2*R2.y"),
    ("diffgeom", "R2.e_x"),
    ("diffgeom", "R2.dx"),
    ("diffgeom", "Differential(R2.x*R2.y)"),
    ("diffgeom", "TensorProduct(R2.dx, R2.dy)"),
    ("diffgeom", "WedgeProduct(R2.dx, R2.dy)"),
    ("diffgeom", "R2.e_x + R2.x*R2.e_y"),
    ("categories", "A"),
    ("categories", "f"),
    ("categories", "g*f"),
    ("categories", "IdentityMorphism(A)"),
    ("categories", "Category('K', FiniteSet(A, B))"),
    ("categories", "Diagram([f, g])"),
    ("categories", "Diagram([f], {f: 'unique'})"),
    ("categories", "Diagram()"),
]


_SYSTEMS = {}


def module_build(lib, module, src):
    ns = public(lib)
    ns["x"] = lib.Symbol("x")
    if module == "vector":
        v = importlib.import_module(lib.__name__ + ".vector")
        ns.update(public(v))
        if lib not in _SYSTEMS:
            # Once: SymPy caches base vectors, and a second system named N
            # would get the first one's.
            _SYSTEMS[lib] = v.CoordSys3D("N"), v.CoordSys3D("M")
        ns["N"], ns["M"] = _SYSTEMS[lib]
    elif module == "diffgeom":
        d = importlib.import_module(lib.__name__ + ".diffgeom")
        rn = importlib.import_module(lib.__name__ + ".diffgeom.rn")
        ns.update(public(d))
        ns.update(public(rn))
    else:
        c = importlib.import_module(lib.__name__ + ".categories")
        ns.update(public(c))
        A, B, C = c.Object("A"), c.Object("B"), c.Object("C")
        ns.update(
            A=A, B=B, C=C, f=c.NamedMorphism(A, B, "f"), g=c.NamedMorphism(B, C, "g")
        )
    return eval(src, ns)


@pytest.mark.parametrize(("module", "src"), MODULE_CASES)
def test_modules(module, src):
    ours = sympy_bela.latex(module_build(sympy_bela, module, src))
    assert ours == sympy.latex(module_build(sympy, module, src))


def build_tensor(lib, src):
    t = importlib.import_module(lib.__name__ + ".tensor")
    ns = public(lib)
    ns.update(public(t))
    ns.update(x=lib.Symbol("x"), y=lib.Symbol("y"))
    return eval(src, ns)


@pytest.mark.parametrize(
    "src",
    [
        "ImmutableDenseNDimArray(x)",
        "ImmutableDenseNDimArray([[1, x], [y, 2]])",
        "ImmutableDenseNDimArray([1, x, y])",
        "ImmutableDenseNDimArray([[[1, 2], [3, 4]], [[5, 6], [7, 8]]])",
        "Array([[x, 1]])",
        "beta",
        "DiracDelta",
        "sin",
        "Function('f_1')",
    ],
)
def test_arrays_and_classes(src):
    assert sympy_bela.latex(build_tensor(sympy_bela, src)) == sympy.latex(
        build_tensor(sympy, src)
    )


def settings_sequence(lib):
    """Consecutive printers with equal, then different settings (bela
    remembers the Rust settings last converted), and a symbol_names dict
    changed in place between calls."""
    LatexPrinter = importlib.import_module(
        lib.__name__ + ".printing.latex"
    ).LatexPrinter
    x, y = lib.symbols("x y")
    e = x * y / 3
    out = [lib.latex(e), lib.latex(e), lib.latex(e, mul_symbol="dot")]
    out += [lib.latex(e, mul_symbol="times"), lib.latex(e, mul_symbol=r"\,")]
    out += [lib.latex(e, mat_delim="("), lib.latex(e, long_frac_ratio=1)]
    out += [lib.latex(e, long_frac_ratio=1.0), lib.latex(e)]
    names = {x: "a"}
    p = LatexPrinter({"symbol_names": names})
    out.append(p.doprint(e))
    names[y] = "b"
    out.append(p.doprint(e))
    names[x] = "c"
    out += [lib.latex(e, symbol_names=names), p.doprint(e), lib.latex(e)]
    return out


def test_settings_reused_only_while_unchanged():
    assert settings_sequence(sympy_bela) == settings_sequence(sympy)


def latex_module(lib):
    return importlib.import_module(lib.__name__ + ".printing.latex")


# "Alpha" is asserted by the guarded upstream test_latex.py::test_translate.
@pytest.mark.parametrize("name", ["", "alpha", "xhat", "foo", "lamda"])
def test_translate(name):
    assert latex_module(sympy_bela).translate(name) == latex_module(sympy).translate(name)


@pytest.mark.parametrize("name", ["hat", "bar", "vec", "dot"])
def test_modifiers(name):
    expected = latex_module(sympy).modifier_dict[name]("x")
    assert latex_module(sympy_bela).modifier_dict[name]("x") == expected


def test_tables_portable_and_unchanged():
    native, reference = latex_module(sympy_bela), latex_module(sympy)
    assert native.accepted_latex_functions == reference.accepted_latex_functions
    assert native.tex_greek_dictionary == reference.tex_greek_dictionary
    assert native.other_symbols == reference.other_symbols


@pytest.mark.parametrize(
    "method",
    [
        "_needs_brackets",
        "_needs_function_brackets",
        "_needs_mul_brackets",
        "_needs_add_brackets",
        "_mul_is_clean",
        "_pow_is_clean",
    ],
)
def test_bracket_helpers(method):
    expected = getattr(latex_module(sympy).LatexPrinter(), method)(
        sympy.Symbol("x") ** 2
    )
    native = getattr(latex_module(sympy_bela).LatexPrinter(), method)(sympy_bela.Symbol("x") ** 2)
    assert native == expected


@pytest.mark.parametrize(
    "kind",
    [
        "list",
        "tuple",
        "dict",
        "set",
        "frozenset",
        "matrix",
        "poly",
        "domain",
        "function",
    ],
)
@pytest.mark.parametrize("separator", ["period", "comma"])
def test_host_object_parity(kind, separator):
    results = []
    for lib in (sympy, sympy_bela):
        x = lib.Symbol("x")
        obj = {
            "list": [x, 2],
            "tuple": (x,),
            "dict": {x: 2, 1: x},
            "set": {x, 2},
            "frozenset": frozenset({x, 2}),
            "matrix": lib.Matrix([[x, 2], [3, 4]]),
            "poly": lib.Poly(x**3 - x + 2, x),
            "domain": lib.QQ,
            "function": lib.gamma,
        }[kind]
        printer = latex_module(lib).LatexPrinter({"decimal_separator": separator})
        results.append(printer.doprint(obj))
    assert results[0] == results[1]


def test_empty_printer_native():
    text = "<&_{}"
    expected = latex_module(sympy).LatexPrinter().emptyPrinter(text)
    assert latex_module(sympy_bela).LatexPrinter().emptyPrinter(text) == expected


def _outcome(fn):
    try:
        return ("ok", fn())
    except Exception as exc:  # noqa: BLE001 - exact error parity is the assertion
        return (type(exc).__name__, str(exc))


@pytest.mark.parametrize(
    "settings",
    [
        {},
        {"mode": "inline"},
        {"mode": "equation*"},
        {"mode": None},
        {"mul_symbol": "dot"},
        {"mul_symbol": []},
        {"imaginary_unit": "rj"},
        {"diff_operator": "rd"},
        {"fold_short_frac": False, "mode": "inline"},
    ],
)
def test_latex_derived_settings(settings):
    def run(lib):
        return _outcome(lambda: latex_module(lib).LatexPrinter(settings)._settings)

    assert run(sympy) == run(sympy_bela)


@pytest.mark.parametrize("value", ["0.5", b"0.5", object()])
def test_latex_real_setting_rejects_non_numeric_values(value):
    with pytest.raises(TypeError, match="must be real number, not"):
        latex_module(sympy_bela).LatexPrinter({"long_frac_ratio": value}).doprint(
            sympy_bela.Symbol("x")
        )
