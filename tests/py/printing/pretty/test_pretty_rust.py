"""``pretty`` (the Rust pretty printer) draws exactly as SymPy's: handpicked
expressions in Unicode and ASCII and with line wrapping, printer subclasses
and ``_pretty`` hooks, the ``stringPict``/``prettyForm`` classes, and
random expressions."""

import importlib
import random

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
        k=lib.Symbol("k", integer=True),
        p=lib.Symbol("p", positive=True),
        A=lib.Symbol("A", commutative=False),
        B=lib.Symbol("B", commutative=False),
        f=lib.Function("f"),
        g=lib.Function("g"),
    )
    perms = importlib.import_module(lib.__name__ + ".combinatorics.permutations")
    ns.update(Permutation=perms.Permutation, Cycle=perms.Cycle)
    ns["Str"] = importlib.import_module(lib.__name__ + ".core.symbol").Str
    return eval(src, ns)


SETTINGS = [
    {"use_unicode": True},
    {"use_unicode": False},
    {"use_unicode": True, "wrap_line": True, "num_columns": 20},
    {"use_unicode": False, "wrap_line": True, "num_columns": 25},
    {"use_unicode": True, "wrap_line": False, "num_columns": 10},
    {"use_unicode": True, "order": "lex"},
    {"use_unicode": True, "order": "rev-lex"},
    {"use_unicode": False, "order": "old"},
    {"use_unicode": True, "order": "none"},
    {"use_unicode": True, "root_notation": False},
    {"use_unicode": True, "use_unicode_sqrt_char": False},
    {"use_unicode": True, "imaginary_unit": "j"},
    {"use_unicode": True, "full_prec": False},
    {"use_unicode": True, "perm_cyclic": False},
]


def check(src, references, **settings):
    ours = sympy_bela.pretty(build(sympy_bela, src), **settings)
    theirs = references[src, tuple(sorted(settings.items()))]
    assert ours == theirs, (src, settings)


EXPRS = [
    # arithmetic
    "x + y + z",
    "x - y",
    "-x",
    "-x - 2*y",
    # Float(-1.0) != -1: the coefficient stays.
    "x - Float(1.0)*y",
    "-Float(1.0)*x - 1",
    "-(Float('1.0', 5)/x + 1)",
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
    "x**Rational(1, 7)",
    "(x**2 + 1)**Rational(1, 3)",
    "sqrt(x + 1)",
    "sqrt(2)",
    "sqrt(12345)",
    "sqrt(x/(y + 1))",
    "1/sqrt(x)",
    "x**(1/y)",
    "x**y**z",
    "(x**y)**z",
    "2**x",
    "Rational(1, 2)**x",
    "Float('1.5')**x",
    "Float('1.5e30')*x",
    "Float('0.1', 30)",
    "Rational(1, 2) + x",
    "Rational(-11, 13) + x/y",
    "Rational(11, 13)*x",
    "-Rational(3, 4)*x**2",
    "Mul(2, 3, evaluate=False)",
    "Mul(-1, x, evaluate=False)",
    "Mul(1, x, evaluate=False)",
    "Mul(x, Rational(1, 2), evaluate=False)",
    "Pow(x, -1, evaluate=False)",
    "Pow(Rational(1, 2), -3, evaluate=False)",
    "Add(x, -y, evaluate=False)",
    "x - y/z - 1",
    "-(x + 1)/(y + 1)",
    "x/(1 + 1/y)",
    "(x + y)/(x - y)**2",
    "A*B",
    "A*B/x",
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
    "x**2*y**3/z**4",
    "Mod(x, y)",
    "x*Mod(x, y)",
    "Mod(x + 1, y)",
    # functions
    "sin(x)",
    "sin(x)**2",
    "sin(x)**(1/x)",
    "sin(x**2)",
    "cos(x + y)",
    "atan2(y, x)",
    "log(x)",
    "log(x, 2)",
    "Abs(x)",
    "Abs(x/y)**2",
    "re(x)",
    "conjugate(x)",
    "conjugate(x + y)**2",
    "floor(x)",
    "ceiling(x/y)",
    "factorial(x)",
    "factorial(x + 1)",
    "factorial(n)**2",
    "factorial2(x)",
    "binomial(x, y)",
    "binomial(x + 1, y)**2",
    "gamma(x)",
    "gamma(x)**2",
    "beta(x, y)",
    "catalan(n)",
    "fibonacci(n)",
    "fibonacci(n, x)",
    "lucas(n)",
    "tribonacci(n)",
    "bernoulli(n)",
    "bernoulli(n, x)",
    "bell(n)",
    "euler(n)",
    "Heaviside(x)",
    "Heaviside(x, 1)",
    "DiracDelta(x)",
    "DiracDelta(x, 2)",
    "Max(x, y)",
    "Min(x, y)**2",
    "f(x)",
    "f(x, y)**2",
    "g(x)*f(y)",
    "Function('alpha')(x)",
    "Function('f_1')(x)",
    "Function('foo^2')(x)",
    "sin(f(x))",
    "polygamma(n, x)",
    "zeta(x)",
    "chebyshevt(n, x)",
    "assoc_legendre(n, x, y)",
    "adjoint(x)",
    "transpose(x)",
    # relations and logic
    "Eq(x, y)",
    "Ne(x, y)",
    "x < y",
    "x <= 1/y",
    "And(x > 1, y < 2)",
    "Or(x > 1, And(y < 2, z > 0))",
    "Not(x > 1)",
    "Xor(x > 1, y < 2)",
    "Implies(x > 1, y < 2)",
    "Equivalent(x > 1, y < 2)",
    "Not(Implies(x > 1, y < 2))",
    "Not(Equivalent(x > 1, y < 2))",
    "Nand(x > 1, y < 2)",
    "Nor(x > 1, y < 2)",
    "ITE(x > 1, y > 1, z > 1)",
    "Piecewise((x, x > 0), (y, True))",
    "Piecewise((x**2/y, x > 0), (1/y, x < -1), (0, True))",
    "x*Piecewise((x, x > 0), (y, True))",
    "Eq(x, 1) | (y > 2)",
    # sets
    "Interval(0, 1)",
    "Interval.open(0, x)",
    "Interval(1, 1)",
    "FiniteSet(1, 2, x)",
    "FiniteSet(x/y, 1)",
    "Union(Interval(0, 1), Interval(2, 3))",
    "Intersection(Interval(0, x), Interval(y, 3))",
    "Complement(Interval(0, 5), FiniteSet(1, 2))",
    "SymmetricDifference(Interval(0, 1), Interval(2, 3))",
    "ProductSet(Interval(0, 1), Interval(2, 3))",
    "ProductSet(Interval(0, 1), Interval(0, 1))",
    "S.Reals",
    "S.Naturals0",
    "S.Integers",
    "S.Complexes",
    "S.EmptySet",
    "S.UniversalSet",
    "Range(10)",
    "Range(3)",
    "Range(1, oo)",
    "Range(-oo, 5)",
    "Range(-oo, oo)",
    "Contains(x, S.Reals)",
    "ConditionSet(x, Eq(x**2, 1), S.Reals)",
    "ConditionSet(x, x > 1)",
    "AccumBounds(1, 2)",
    # calculus
    "Derivative(f(x), x)",
    "Derivative(f(x), x, 2)",
    "Derivative(f(x, y), x, y)",
    "Derivative(f(x, y), x, 2, y)",
    "Derivative(x**2, x)",
    "Derivative(f(x), (x, n))",
    "Integral(x**2, x)",
    "Integral(x**2, (x, 0, 1))",
    "Integral(x/y, (x, 0, 1), (y, 1, z))",
    "Integral(x + y, x, y)",
    "Integral(sin(x), (x, 0, pi))",
    "Sum(x, (x, 1, n))",
    "Sum(x**2/y, (x, 1, n))",
    "Sum(x + 1, (x, 1, n), (y, 0, z))",
    "Sum(1/x**2, (x, 1, oo))",
    "Product(x, (x, 1, n))",
    "Product(x**2/y, (x, 1, n), (y, 2, z))",
    "Limit(1/x, x, 0)",
    "Limit(sin(x)/x, x, 0, '-')",
    "Limit(x + 1, x, oo)",
    "Limit(f(x)*g(x), x, 0, '+-')",
    "O(x**2)",
    "O(x**2, (x, 1))",
    "O(x*y, x, y)",
    "Subs(f(x), x, 1)",
    "Subs(f(x, y)/y, (x, y), (1, 2))",
    # containers
    "Tuple(x, y)",
    "Tuple(x)",
    "Tuple(x/y, 1)",
    "Dict({x: 1, y: x/y})",
    "Lambda(x, x**2)",
    "Lambda((x, y), x + y)",
    "Matrix([[1, x], [y**2, 2]])",
    "Matrix([[x/y, 1]])",
    "Matrix([])",
    "ImmutableMatrix([[1, 2], [3, 4]])",
    "[x, 1/x]",
    "(x,)",
    "(x, y/z)",
    "{x: 1/y, y: 2}",
    "{x, y}",
    "set()",
    "frozenset([x])",
    "frozenset()",
    "'hello'",
    "None",
    "1.5",
    "sin",
    "Function('f')",
    "gamma",
    "Permutation([1, 0, 2])",
    "Permutation([2, 0, 1])",
    "Cycle(1, 2)",
    "Cycle()",
    "Symbol('alpha_1')",
    "Symbol('xdot')",
    "Symbol('x_2^3')",
    "Symbol('a_b')",
    "Symbol('Beta_tilde')",
    "Str('hello')",
    "Poly(x**2 + 1)",
    "ZZ",
    "QQ",
]


LONG_LINE = "+".join(f"x**{i}*y**{i + 1}" for i in range(30))
WRAP_CASES = [
    (LONG_LINE, {"use_unicode": unicode, "num_columns": cols})
    for cols in (20, 40, 81)
    for unicode in (True, False)
] + [(f"Integral({LONG_LINE}, x)", {"use_unicode": True, "num_columns": 60})]


@pytest.fixture(scope="module")
def pretty_references(stored_reference_store, request):
    cases = [(src, settings) for settings in SETTINGS for src in EXPRS] + WRAP_CASES
    answers = stored_reference_store.expected(
        "SymPy pretty printer output for fixed Unicode, ASCII and wrap cases",
        {"cases": cases},
        lambda: [
            sympy.pretty(build(sympy, src), **settings) for src, settings in cases
        ],
        test=request.node.nodeid,
    )
    keys = ((src, tuple(sorted(settings.items()))) for src, settings in cases)
    return dict(zip(keys, answers, strict=True))


@pytest.mark.parametrize("src", EXPRS)
def test_default(src, pretty_references):
    check(src, pretty_references, use_unicode=True)
    check(src, pretty_references, use_unicode=False)


@pytest.mark.parametrize("settings", SETTINGS, ids=repr)
def test_settings(settings, pretty_references):
    for src in EXPRS:
        check(src, pretty_references, **settings)


def test_long_lines_wrap(pretty_references):
    for src, settings in WRAP_CASES:
        check(src, pretty_references, **settings)


def test_printer_subclass():
    def make(lib):
        base = importlib.import_module(
            lib.__name__ + ".printing.pretty.pretty"
        ).PrettyPrinter
        form = importlib.import_module(
            lib.__name__ + ".printing.pretty.stringpict"
        ).prettyForm

        class P(base):
            def _print_Symbol(self, e, bold_name=False):
                p = super()._print_Symbol(e)
                return form(*p.left("S"))

            def _print_sin(self, e):
                arg = self._print(e.args[0])
                return form(*arg.parens()).__pow__(form("2"))

        return P

    for src in ["x + y**2", "sin(x)**2 + f(x)", "[x, sin(y)]", "Matrix([[x, sin(y)]])"]:
        for u in (True, False):
            ours = make(sympy_bela)({"use_unicode": u}).doprint(build(sympy_bela, src))
            theirs = make(sympy)({"use_unicode": u}).doprint(build(sympy, src))
            assert ours == theirs, src


def test_pretty_hook():
    def make(lib):
        form = importlib.import_module(
            lib.__name__ + ".printing.pretty.stringpict"
        ).prettyForm

        class E(lib.Expr):
            def _pretty(self, printer):
                arg = printer._print(self.args[0])
                return form(*arg.parens("[", "]")) ** form("E")

        return E

    for build_expr in [
        lambda E, x: E(x),
        lambda E, x: E(x) + x**2,
        lambda E, x: E(x / (x + 1)),
        lambda E, x: [E(x), 2],
    ]:
        for u in (True, False):
            ours = sympy_bela.pretty(
                build_expr(make(sympy_bela), sympy_bela.Symbol("x")), use_unicode=u
            )
            theirs = sympy.pretty(
                build_expr(make(sympy), sympy.Symbol("x")), use_unicode=u
            )
            assert ours == theirs


def test_stringpict_api():
    def run(lib):
        sp = importlib.import_module(lib.__name__ + ".printing.pretty.stringpict")
        s, P = sp.stringPict, sp.prettyForm
        a = P("x")
        b = P("y", binding=P.ADD)
        frac = P("1") / P("x + 1")
        out = [
            str(s("10").right(" + ", s("1\r-\r2", 1))[0]),
            repr(s("ab")),
            repr(a * b),
            repr(P.__mul__(a, P("-1"), b)),
            repr(P.__add__(a, b, P("-z", binding=P.NEG))),
            repr(frac ** P("2")),
            repr(P(*frac.parens())),
            repr(P(*frac.parens("[", "]", ifascii_nougly=True))),
            repr(P(*frac.below(s.LINE, "abc"))),
            repr(P(*frac.above("q"))),
            repr(s.stack("a", s.LINE, "bcd")),
            frac.height(),
            frac.width(),
            frac == "  1  \n-----\nx + 1",
            frac[1],
            len(P("abc")),
            s.equalLengths(["a", "bcd"]),
            repr(s(*a.leftslash())),
        ]
        return out

    for u in (True, False):
        flags = [
            importlib.import_module(lib.__name__ + ".printing.pretty.pretty_symbology")
            for lib in (sympy_bela, sympy)
        ]
        prev = [m.pretty_use_unicode(u) for m in flags]
        try:
            assert run(sympy_bela) == run(sympy)
        finally:
            for m, f in zip(flags, prev, strict=True):
                m.pretty_use_unicode(f)


def test_symbology():
    def run(lib):
        ps = importlib.import_module(lib.__name__ + ".printing.pretty.pretty_symbology")
        out = []
        for u in (True, False):
            prev = ps.pretty_use_unicode(u)
            try:
                out += [
                    ps.xobj("(", 4),
                    ps.vobj("{", 4),
                    ps.hobj("-", 3),
                    ps.xsym("<="),
                    ps.pretty_symbol("beta_12"),
                    ps.pretty_symbol("x^ab_c"),
                    ps.pretty_symbol("xhatdot"),
                    ps.pretty_symbol("A", True),
                    ps.annotated("F"),
                    ps.annotated("G"),
                    ps.pretty_atom("Pi", "pi"),
                ]
            finally:
                ps.pretty_use_unicode(prev)
        out += [
            ps.center("a", 4),
            ps.center_pad(1, 4),
            ps.line_width("x\N{COMBINING DOT ABOVE}"),
            ps.is_combining("\N{COMBINING DOT ABOVE}"),
            ps.center_accent("abc", "\N{COMBINING TILDE}"),
            ps.is_subscriptable_in_unicode("12"),
            ps.greek_unicode,
            ps.sub,
            ps.sup,
            ps.atoms_table["Union"],
            ps.root[3],
            ps.frac[(1, 2)],
            ps.modifier_dict["hat"]("x"),
        ]
        return out

    assert run(sympy_bela) == run(sympy)


def random_expr(rng, depth):
    leaves = [
        "x",
        "y",
        "z",
        "n",
        "1",
        "2",
        "-1",
        "-3",
        "Rational(1, 2)",
        "Rational(-2, 3)",
        "Rational(22, 17)",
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
            "sin({a})**({b})",
            "exp({a})",
            "log({a})",
            "Abs({a})",
            "f({a})",
            "factorial({a})",
            "Mul({a}, {b}, evaluate=False)",
            "Pow({a}, {b}, evaluate=False)",
            "Add({a}, {b}, evaluate=False)",
            "conjugate({a})",
            "binomial({a}, {b})",
            "-({a})",
            "Tuple({a}, {b})",
            "Derivative(f(x)*({a}), x)",
            "Integral({a}, (x, 0, {b}))",
            "Sum({a}, (n, 1, {b}))",
            "Piecewise(({a}, x > 0), ({b}, True))",
            "Matrix([[{a}, {b}]])",
        ]
    )
    return form.format(a=a, b=b)


@pytest.mark.slow  # full comparison of 1,000 generated expression trees
@pytest.mark.parametrize("seed", range(40))
def test_random(seed):
    rng = random.Random(seed)
    for _ in range(25):
        src = random_expr(rng, 3)
        settings = rng.choice(SETTINGS)
        try:
            theirs = build(sympy, src)
            ours = build(sympy_bela, src)
            expected = sympy.pretty(theirs, **settings)
        except Exception:  # noqa: BLE001, S112 (an expression one side can't build or print)
            continue
        if str(ours) != str(theirs):
            continue  # built differently (an evaluation difference)
        assert sympy_bela.pretty(ours, **settings) == expected, (src, settings)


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


MODULE_CASES = [
    ("vector", "N.i"),
    ("vector", "N.x"),
    ("vector", "3*N.i + x*N.j"),
    ("vector", "N.i - N.k"),
    ("vector", "(x + 1)*N.j - N.k + N.i/x"),
    ("vector", "2*M.i"),
    ("vector", "x/(x + 1)*N.j + N.k"),
    ("vector", "(x**2 + 1)*N.j + N.k/x"),
    ("vector", "Vector.zero"),
    ("vector", "N.x*N.i"),
    ("vector", "N.i | N.j"),
    ("vector", "(N.i | N.j) + x*(N.k | N.k)"),
    ("vector", "Cross(N.i, N.j)"),
    ("vector", "Dot(N.i, x*N.j)"),
    ("vector", "Curl(N.x*N.j)"),
    ("vector", "Divergence(N.x*N.j)"),
    ("vector", "Gradient(N.x**2)"),
    ("vector", "Laplacian(N.x*N.y)"),
    ("vector", "N"),
    ("diffgeom", "R2.x"),
    ("diffgeom", "R2.x**2*R2.y"),
    ("diffgeom", "R2.e_x"),
    ("diffgeom", "R2.dx"),
    ("diffgeom", "Differential(R2.x*R2.y)"),
    ("diffgeom", "TensorProduct(R2.dx, R2.dy)"),
    ("diffgeom", "WedgeProduct(R2.dx, R2.dy)"),
    ("diffgeom", "R2.e_x + R2.x*R2.e_y"),
    ("diffgeom", "R2_origin"),
    ("diffgeom", "R2"),
    ("categories", "A"),
    ("categories", "f"),
    ("categories", "g*f"),
    ("categories", "IdentityMorphism(A)"),
    ("categories", "Category('K', FiniteSet(A, B))"),
    ("categories", "Diagram([f, g])"),
    ("categories", "Diagram([f], {f: 'unique'})"),
    ("categories", "Diagram()"),
]


@pytest.mark.parametrize(("module", "src"), MODULE_CASES)
def test_modules(module, src):
    for u in (True, False):
        try:
            theirs = sympy.pretty(module_build(sympy, module, src), use_unicode=u)
        except NotImplementedError:
            with pytest.raises(NotImplementedError):
                sympy_bela.pretty(module_build(sympy_bela, module, src), use_unicode=u)
            continue
        assert sympy_bela.pretty(module_build(sympy_bela, module, src), use_unicode=u) == theirs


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
        "ImmutableDenseNDimArray([[[1, 2]]])",
        "Array([[x, 1]])",
    ],
)
def test_arrays(src):
    for u in (True, False):
        assert sympy_bela.pretty(build_tensor(sympy_bela, src), use_unicode=u) == sympy.pretty(
            build_tensor(sympy, src), use_unicode=u
        )


@pytest.mark.parametrize("unicode", [False, True])
def test_array_derivative_inherits_derivative_renderer(unicode):
    def expression(lib):
        x = lib.Symbol("x")
        f = lib.Function("f")
        return lib.conjugate(lib.Derivative(f(x) * lib.Matrix([[lib.E, x]]), x))

    assert sympy_bela.pretty(expression(sympy_bela), use_unicode=unicode) == sympy.pretty(
        expression(sympy), use_unicode=unicode
    )


def _pretty_printer(lib):
    return importlib.import_module(
        lib.__name__ + ".printing.pretty.pretty"
    ).PrettyPrinter


@pytest.mark.parametrize(
    "kind",
    [
        "list",
        "tuple",
        "dict",
        "set",
        "frozenset",
        "matrix",
        "domain",
        "function",
        "permutation",
        "cycle",
    ],
)
@pytest.mark.parametrize("unicode", [False, True])
def test_host_object_public_parity(kind, unicode):
    outputs = []
    for lib in (sympy, sympy_bela):
        comb = importlib.import_module(lib.__name__ + ".combinatorics")
        x = lib.Symbol("x")
        obj = {
            "list": [x, 2],
            "tuple": (x,),
            "dict": {x: 2, 1: x},
            "set": {x, 2},
            "frozenset": frozenset({x, 2}),
            "matrix": lib.Matrix([[x, 2], [3, 4]]),
            "domain": lib.QQ,
            "function": lib.gamma,
            "permutation": comb.Permutation([1, 0, 2]),
            "cycle": comb.Cycle(0, 1),
        }[kind]
        printer = _pretty_printer(lib)({"use_unicode": unicode, "wrap_line": False})
        outputs.append(printer.doprint(obj))
    assert outputs[0] == outputs[1]


def _pict_state(pict):
    return pict.s, pict.picture, pict.baseline, pict.binding


@pytest.mark.parametrize("protocol", range(6))
def test_picture_codec_preserves_pickle_and_independent_results(protocol):
    import copy
    import pickle

    from sympy_bela.sympy.printing.pretty.stringpict import prettyForm

    picture = prettyForm("x\ny", 1, 0)
    picture.marker = "user state"
    if protocol < 2:
        with pytest.raises(pickle.PicklingError):
            pickle.dumps(picture, protocol=protocol)
        cloned = copy.deepcopy(picture)
        assert _pict_state(cloned) == _pict_state(picture)
        assert cloned.marker == "user state"
        return
    restored = pickle.loads(pickle.dumps(picture, protocol=protocol))
    cloned = copy.deepcopy(picture)
    assert _pict_state(restored) == _pict_state(cloned) == _pict_state(picture)
    assert restored.marker == cloned.marker == "user state"


@pytest.mark.parametrize("unit", ["i", "j", "k", None, 1, []])
def test_pretty_initialization(unit):
    def run(lib):
        try:
            return ("ok", _pretty_printer(lib)({"imaginary_unit": unit})._settings)
        except Exception as exc:  # noqa: BLE001 - exact error parity is the assertion
            return (type(exc).__name__, str(exc))

    assert run(sympy_bela) == run(sympy)
