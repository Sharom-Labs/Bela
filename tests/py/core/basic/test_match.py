"""Pattern matching (``match``, ``matches``, ``replace``, ``find``, ``count``,
``has`` and ``collect`` with Wilds) against SymPy.

Each case is a source string evaluated in a SymPy and a bela namespace;
match dicts compare as sorted ``(srepr(k), srepr(v))`` lists (and their
insertion order separately), expressions by ``srepr``.
"""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

MATCH = [
    # more
    "(x**2 + 2*x + 1).match(a*x**2 + b*x + c)",
    "(x**2 + 2*x + 1).match(ax*x**2 + bx*x + cx)",
    "(sin(x)**2 + cos(x)**2).match(sin(a)**2 + cos(a)**2)",
    "(sin(x)**2 + cos(y)**2).match(sin(a)**2 + cos(a)**2)",
    "exp(2*x).match(exp(a*x))",
    "exp(x)**2",
    "(exp(x)**2).match(exp(a))",
    "(E**x).match(E**a)",
    "(2**x).match(a**b)",
    "(x**-1).match(1/a)",
    "(1/x**2).match(a**b)",
    "sqrt(x).match(x**a)",
    "sqrt(x).match(a**b)",
    "(1/sqrt(x)).match(x**a)",
    "(x*sqrt(x)).match(x**a)",
    "(x**3).match(a**2)",
    "(x**4).match(a**2)",
    "(x**4).match(a**-2)",
    "(8*x**3).match(a**3)",
    "(x*y).match(a**2)",
    "Rational(1, 2).match(a**b)",
    "Rational(1, 4).match(a**2)",
    "S(4).match(a**2)",
    "S(8).match(a**3)",
    "(2*x + 2*y).match(a*(x + y))",
    "(2*x + 2*y).match(a*b)",
    "(x + y + z).match(a + b)",
    "(x + y + z).match(a + b + c)",
    "(x*y*z).match(a*b*c)",
    "(x + 2*y).match(a + 2*b)",
    "(3*x + 6*y).match(3*(a + 2*b))",
    "(-x - y).match(-a)",
    "(-x - y).match(-a - b)",
    "(x - y).match(a - b)",
    "(x - y).match(a + b)",
    "(5*x).match(a*x + b*x)",
    "(5*x).match(ax*x + bx)",
    "(3*x*y).match(a*x*y)",
    "(3*x*y + 2).match(a*x*y + b)",
    "f(x + 1).match(f(a + 1))",
    "f(x + 1).match(f(a))",
    "f(x, y).match(f(a, b))",
    "f(x, x).match(f(a, a))",
    "f(x, y).match(f(a, a))",
    "g(x).match(f(a))",
    "sin(x + y).match(sin(a + b))",
    "(sin(x)*cos(x)).match(sin(a)*cos(a))",
    "(sin(x)*cos(y)).match(sin(a)*cos(a))",
    "log(x*y).match(log(a))",
    "log(x**2).match(log(a**b))",
    "(log(x) + log(y)).match(log(a) + log(b))",
    "Abs(x - 1).match(Abs(a))",
    "Abs(x - 1).match(Abs(a - 1))",
    "atan2(y, x).match(atan2(a, b))",
    "Max(x, y).match(Max(a, b))",
    "Min(x, 1).match(Min(a, b))",
    "floor(x/2).match(floor(a*x))",
    "(x < y).match(a < b)",
    "Eq(x, 2*y).match(Eq(a, 2*b))",
    "Eq(x, y).match(Eq(a, a))",
    "(x > 1).match(a < b)",
    "Tuple(x, y).match(Tuple(a, b))",
    "Tuple(x, y, z).match(Tuple(a, b))",
    "Piecewise((x, x > 0), (0, True)).match(Piecewise((a, b), (0, True)))",
    "(x + oo).match(a + oo)",
    "(oo*x).match(a*oo)",
    "(-oo*x).match(a*oo)",
    "oo.match(a)",
    "nan.match(a)",
    "zoo.match(a)",
    "(I*x).match(a*x)",
    "(I*x).match(I*a)",
    "(x + I*y).match(a + I*b)",
    "(2*I*x).match(a*I)",
    "(x**2*y**2).match(a**2)",
    "(x**2*y**2).match((a*b)**2)",
    "(x*exp(x)).match(a*exp(b))",
    "(x*exp(x) + exp(x)).match(a*exp(b) + exp(b))",
    "(x**2*sin(x)).match(x**a*sin(x))",
    "(sin(x)).match(x**a*sin(x))",
    "(2.5*x).match(a*x)",
    "(2.0*x).match(2*a)",
    "(x + 2.5).match(a + 2.5)",
    "Float(3.0).match(3*a)",
    "(x/y).match(a/b)",
    "((x + 1)/(x - 1)).match(a/b)",
    "((x + 1)/(x - 1)).match((x + a)/(x + b))",
    "(1/(x**2 + 1)).match(1/(a**2 + 1))",
    "(1/(x**2 + 1)).match(a/(x**2 + b))",
    "(x**2 + 1).match(a**2 + b**2)",
    "(x*f(x)).match(a*f(x))",
    "(x*f(x) + f(x)).match(a*f(x))",
    "(x*f(x) + f(x)).match(a*f(x) + b)",
    "(x*f(x) + f(x)).match(afx2*f(x) + bfx2)",
    "(f(x)**2).match(f(a)**b)",
    "(f(x)**2*g(x)).match(f(a)**b*g(a))",
    "Derivative(f(x), x).match(Derivative(f(a), a))",
    "Derivative(f(x), x).match(Derivative(a, x))",
    "Subs(f(x), x, 1).match(Subs(f(a), a, b))",
    "x.match(x + a)",
    "x.match(x*a)",
    "S(0).match(a*x)",
    "S(0).match(a + x)",
    "S(1).match(a*x + b)",
    "S(2).match(a + b)",
    "S(2).match(a*b)",
    "(x + 1).match(ax + bx)",
    "(x + 1).match(ax*x + bx)",
    "(2*x + 1).match(ax*x + bx)",
    "(2*x).match(ax*x + bx)",
    "(2*x**2 + 3*x).match(ax*x**2 + bx*x + cx)",
    "(x**3).match(ax*x**bx)",
    "(5*x**3).match(ax*x**bx)",
    "(5/x**3).match(ax*x**bx)",
    "(5*x**y).match(ax*x**bx)",
    "(sin(x)**3).match(sin(a)**b)",
    "(sin(x)**3*cos(x)).match(sin(a)**b*cos(a)**c)",
    "(sin(x)**3*cos(x)**2).match(ax*sin(x)**bx*cos(x)**cx)",
]

# -- has, find, count, xreplace, Wild attributes ------------------------------

OTHER = [
    "(x + y + 1).has(x + 1)",
    "(x + y + 1).has(x + z)",
    "(2*x*y).has(2*x)",
    "(2*x*y).has(x*y)",
    "(2*x*y).has(x*z)",
    "sin(x + y + 1).has(y + 1)",
    "(x**2).has(Symbol)",
    "(x**2).has(Wild)",
    "(2*p).has(Wild)",
    "S(1).has(Wild)",
    "x.has(Wild)",
    "(x + F).has(WildFunction)",
    "(a + x).has(a)",
    "(a + x).has(b)",
    "f(x).diff(x).has(f)",
    "f(x).diff(x).has(Derivative)",
    "(x + y + 2 + sin(3*x)).find(lambda u: u.is_Integer)",
    "(x + y + 2 + sin(3*x)).find(lambda u: u.is_Symbol)",
    "(x + y + 2 + sin(3*x)).find(lambda u: u.is_Symbol, group=True)",
    "(x + y + 2 + sin(3*x)).find(Integer)",
    "(x + y + 2 + sin(3*x)).find(Integer, group=True)",
    "(x + y + 2 + sin(3*x)).find(Symbol, group=True)",
    "(sin(sin(x)) + sin(x) + cos(x) + x).find(sin(a))",
    "(sin(sin(x)) + sin(x) + cos(x) + x).find(sin(a), group=True)",
    "(sin(sin(x)) + sin(x) + cos(x) + x).find(sin)",
    "(sin(sin(x)) + sin(x) + cos(x) + x).find(sin, group=True)",
    "(sin(sin(x)) + sin(x) + cos(x) + x).find(a + b)",
    "(x**2 + sin(x**3) + 2).find(a**2)",
    "(x**2 + sin(x**3) + 2).find(x**a)",
    "(x + y + 2 + sin(3*x)).count(lambda u: u.is_Integer)",
    "(x + y + 2 + sin(3*x)).count(lambda u: u.is_Symbol)",
    "(x + y + 2 + sin(3*x)).count(Integer)",
    "(x + y + 2 + sin(3*x)).count(Symbol)",
    "(x + y + 2 + sin(3*x)).count(2)",
    "(x + y + 2 + sin(3*x)).count(sin)",
    "(x + y + 2 + sin(3*x)).count(sin(a))",
    "f(x).count(f(x))",
    "f(x).diff(x).count(f(x))",
    "f(x).diff(x).count(x)",
    "(x + a).xreplace({a: y})",
    "(x + a).subs(a, y)",
    "str(a)",
    "str(x + a)",
    "str(F)",
    "str(f(x) + F)",
    "repr(a*x)",
    "srepr(Wild('k', exclude=[x]))",
    "srepr(Wild('k', positive=True))",
    "srepr(Wild('k', integer=True, positive=True))",
    "srepr(WildFunction('H', nargs=2))",
    "srepr(a + b + x + y + F + Dummy('d', dummy_index=7))",
    "str(a**2 + b*x + c)",
    "sstr(Wild('k')*x**2)",
    "Wild('k', positive=True).is_positive",
    "Wild('k', positive=True).is_real",
    "a.is_commutative",
    "a.is_Wild",
    "a.is_Symbol",
    "a.is_Atom",
    "F.is_Function",
    "F.is_Atom",
    "F.is_Symbol",
    "F.is_commutative",
    "a.name",
    "F.name",
    "Wild('k', exclude=[x, y]).exclude",
    "Wild('k') == Wild('k')",
    "Wild('k') == Wild('k', exclude=[x])",
    "Wild('k') == Symbol('k')",
    "Wild('k', exclude=[x]) == Wild('k', exclude=[x])",
    "WildFunction('H') == WildFunction('H')",
    "sorted([a, x, Symbol('a')], key=default_sort_key)",
    "sorted([F, f(x), x, a], key=default_sort_key)",
    "(x + a + Symbol('a') + y).args",
    "(x*a*Symbol('a')*F).args",
    "(a + b).free_symbols",
    "symbols('k m', cls=Wild)",
    "(x + a).diff(a)",
    "latex(a + x**b)",
    "Add._combine_inverse(x + 2, S(3))",
    "Mul._combine_inverse(2.0*x, S(2))",
    "Mul._combine_inverse(S(2.0), S(2))",
    "Mul._combine_inverse(S(2), Float(2.0))",
    "Mul._combine_inverse(6*x, S(3))",
]

# -- replace (sympy/core/tests/test_expr.py, Basic.replace's docstring) -------

REPLACE = [
    "(log(sin(x)) + tan(sin(x**2))).replace(sin(a), tan(a))",
    "(log(sin(x)) + tan(sin(x**2))).replace(sin(a), tan(a/2))",
    "(log(sin(x)) + tan(sin(x**2))).replace(sin(a), a)",
    "sin(x).replace(sin, cos, map=True)",
    "(x*y).replace(Mul, Add)",
    "(x*y).replace(Mul, lambda *args: sin(2*Mul(*args)))",
    "(x*y).replace(a*x, a)",
    "(2*x + y).replace(a*x + b, b - a)",
    "(x*(x*y + 1)).replace(lambda x: x.is_Mul, lambda x: 2*x)",
    "(f(1) + f(0)).replace(f(a), lambda a: f(a + 1), exact=False)",
    "(f(1) + f(0)).replace(f(a), lambda a: f(a + 1), exact=True)",
    "(x**(1 + y)).replace(x**(1 + a), lambda a: x**-a, exact=False)",
    "(x**(1 + y)).replace(x**(1 + a), lambda a: x**-a, exact=True)",
    "(x**y).replace(x**(1 + a), lambda a: x**-a, exact=False)",
    "(x**y).replace(x**(1 + a), lambda a: x**-a, exact=True)",
    (
        "(1 + x**(1 + y)).replace(lambda x: x.is_Pow and x.exp.is_Add"
        " and x.exp.args[0] == 1, lambda x: x.base**(1 - (x.exp - 1)))"
    ),
    "(x**2 + x**3).replace(Pow, lambda b, e: b**e/e)",
    "(x**2 + x**3).replace(Pow, lambda b, e: b**e/e, map=True)",
    "(sin(x) + cos(x)).replace(sin(a), cos(a), map=True)",
    "(sin(sin(x))).replace(sin, cos)",
    "(sin(sin(x))).replace(sin(a), cos(a))",
    "(sin(sin(x))).replace(sin(a), cos(a), simultaneous=False)",
    "(x + y).replace(x, y)",
    "(x + y + z).replace(x + y, z)",
    "(x*y*z).replace(x*a, a**2)",
    "(f(x) + f(y)).replace(F, lambda F: F**2)",
    "(f(x) + g(y)).replace(f, g)",
    "(f(x) + g(y)).replace(AppliedUndef, sin)",
    "(sin(x) + cos(x) + exp(x)).replace(TrigonometricFunction, lambda arg: arg)",
    "(sin(x) + log(x)).replace(Function, lambda *args: Add(*args))",
    "(x + 2*y + 3).replace(Integer, lambda: S(7))",
    "(x + 2*y + 3).replace(lambda e: e.is_Integer, lambda e: e + 1)",
    "(x + 2*y + 3).replace(lambda e: e.is_Integer, lambda e: e + 1, simultaneous=False)",
    "(x**2 + y**2).replace(a**2, a**3)",
    "(x**2 + y**2).replace(a**2, a**3, map=True)",
    "(exp(x) + exp(2*y)).replace(exp(a), exp(2*a))",
    "(sqrt(x) + 1/x).replace(Pow, lambda b, e: b)",
    "(x*sin(x)).replace(sin(a), a, map=True)",
    "(2*x + 3*x**2).replace(Wild('k', exclude=[x])*x, 0)",
    "(2*x + 3*y).replace(Wild('k', properties=[lambda e: e.is_Integer])*a, a)",
    "Eq(x, y).replace(Eq, Ne)",
    "(x < y).replace(a < b, b < a)",
    "Tuple(x, sin(x)).replace(sin, cos)",
]

ERRORS = [
    "(x + y).replace(sin, 2)",
    "(x + y).replace(x*y, x.is_real)",
    "(x + y).replace(x.is_real, 1)",
    "(x + y).replace(lambda d: d.is_Number, 1)",
    # AssocOp's collection retry uses collect's default exact=False.
    "(x**-oo).match(ax*x**2 + bx*x + cx)",
    "(x**oo).match(ax*x**2 + bx*x)",
    "(x**-oo).match(ax*x**2 + cx)",
    "exp(x**-oo).match(exp(ax*x**2 + bx*x + cx))",
    "(x**oo + x).match(ax*x + bx)",
    "(zoo*x**2).match(ax*x**2 + bx*x)",
    "(x**-oo*y + x*y).match(ax*x**2 + bx*x)",
]

# -- collect with Wild patterns (sympy/simplify/tests/test_radsimp.py) -------

COLLECT = [
    "collect(u*x**y - v*x**y, w1**y)",
    "collect(u*x**y + v*x**y, w1**y, evaluate=False)",
    "collect(f(x) + u*f(x), f(w1))",
    "collect(f(x) + u*f(x), f(w1), evaluate=False)",
    "collect(f(x) + u*f(x) + g(x), f(w1))",
    "collect(f(x) + f(x)*Derivative(f(x), x) + Derivative(f(x), x), Wild('w'))",
    "collect(x**2*u + x*v + x**2*v, w1**2)",
    "collect(sin(x)*u + sin(x)*v + cos(x), sin(w1))",
    "collect(sin(x)*u + sin(y)*v + cos(x), sin(w1))",
    "collect(u*exp(x) + v*exp(x) + x, exp(w1))",
    "collect(u*x + v*x + y, w1*x)",
    "collect(u*x*y + v*x*y, x*w1)",
    "collect(u*f(x) + v*f(x) + g(x), F)",
]

ALL = MATCH + OTHER + REPLACE + ERRORS + COLLECT


# -- random patterns ----------------------------------------------------------


def _random_cases(n, seed=20261019):
    rnd = random.Random(seed)
    atoms = ["x", "y", "z", "2", "3", "-1", "Rational(1, 2)"]
    funcs = ["sin", "cos", "exp", "log", "f"]

    def expr(d):
        if d == 0 or rnd.random() < 0.3:
            return rnd.choice(atoms)
        k = rnd.random()
        if k < 0.35:
            return f"({expr(d - 1)} + {expr(d - 1)})"
        if k < 0.7:
            return f"({expr(d - 1)}*{expr(d - 1)})"
        if k < 0.85:
            return f"({expr(d - 1)})**{rnd.choice(['2', '3', '-1', 'y'])}"
        return f"{rnd.choice(funcs)}({expr(d - 1)})"

    wilds = ["a", "b", "c", "ax", "bx"]

    def pattern(d):
        if d == 0 or rnd.random() < 0.35:
            return rnd.choice(wilds + ["x", "y", "2"])
        k = rnd.random()
        if k < 0.35:
            return f"({pattern(d - 1)} + {pattern(d - 1)})"
        if k < 0.7:
            return f"({pattern(d - 1)}*{pattern(d - 1)})"
        if k < 0.85:
            return f"({pattern(d - 1)})**{rnd.choice(['2', 'b', '-1'])}"
        return f"{rnd.choice(funcs)}({pattern(d - 1)})"

    cases = []
    while len(cases) < n:
        e, p = expr(3), pattern(2)
        if rnd.random() < 0.8:
            cases.append(f"S({e}).match(S({p}))")
        else:
            cases.append(f"S({e}).replace(S({p}), x)")
    return cases


def _derived_cases(n, seed=7):
    """Patterns made from the expression itself, with some subtrees (and
    some numbers) turned into Wilds, so that most of them match."""
    rnd = random.Random(seed)
    leaves = ["x", "y", "z", "2", "3", "-1", "Rational(1, 3)", "pi"]
    funcs = ["sin", "cos", "exp", "log", "f", "g"]

    def tree(d):
        if d == 0 or rnd.random() < 0.25:
            return rnd.choice(leaves)
        k = rnd.random()
        if k < 0.35:
            return (
                "+",
                tree(d - 1),
                tree(d - 1),
                *([tree(d - 1)] if rnd.random() < 0.3 else []),
            )
        if k < 0.7:
            return ("*", tree(d - 1), tree(d - 1))
        if k < 0.85:
            return ("**", tree(d - 1), rnd.choice(["2", "3", "-1", "-2", "y"]))
        return (rnd.choice(funcs), tree(d - 1))

    def show(t, wilds=None):
        if isinstance(t, str):
            return t
        if wilds is not None and rnd.random() < 0.3:
            return rnd.choice(wilds)
        op, *args = t
        w = [show(a, wilds) for a in args]
        if op in ("+", "*"):
            return "(" + f" {op} ".join(w) + ")"
        if op == "**":
            return f"({w[0]})**{w[1]}"
        return f"{op}({w[0]})"

    cases = []
    while len(cases) < n:
        t = tree(3)
        e = show(t)
        p = show(t, ["a", "b", "c", "ax", "bx", "q"])
        kind = rnd.random()
        if kind < 0.75:
            cases.append(f"S({e}).match(S({p}))")
        elif kind < 0.9:
            cases.append(f"S({e}).replace(S({p}), z**2, map=True)")
        else:
            cases.append(f"S({e}).find(S({p}))")
    return cases


RANDOM = _random_cases(150) + _derived_cases(250)


# -- running ----------------------------------------------------------------


def namespace(M):
    ns = public(M)
    core = M.core.function
    trig = M.functions.elementary.trigonometric
    ns.update(
        AppliedUndef=core.AppliedUndef,
        TrigonometricFunction=trig.TrigonometricFunction,
    )
    Wild, Symbol = M.Wild, M.Symbol
    x, y, z = M.symbols("x y z")
    f, g = M.Function("f"), M.Function("g")
    ns.update(
        x=x,
        y=y,
        z=z,
        t=Symbol("t"),
        u=Symbol("u"),
        v=Symbol("v"),
        f=f,
        g=g,
        F=M.WildFunction("F"),
        a=Wild("a"),
        b=Wild("b"),
        c=Wild("c"),
        p=Wild("p"),
        q=Wild("q"),
        r=Wild("r"),
        w1=Wild("w1"),
        X=Wild("X"),
        Y=Wild("Y"),
        N=Wild("N"),
        A=Wild("A"),
        B=Wild("B"),
        ax=Wild("ax", exclude=[x]),
        bx=Wild("bx", exclude=[x]),
        cx=Wild("cx", exclude=[x]),
        dx=Wild("dx", exclude=[x]),
        wx=Wild("wx", exclude=[x]),
        afx=Wild("afx", exclude=[f, x]),
        bf=Wild("bf", exclude=[f]),
        afx2=Wild("afx2", exclude=[f(x)]),
        bfx2=Wild("bfx2", exclude=[f(x)]),
        phi=Symbol("phi"),
        r_=Symbol("r"),
        gamma=Symbol("gamma"),
        mu=Symbol("mu"),
        rr=Symbol("rr", rational=True),
        xr=Symbol("x", real=True),
        yr=Symbol("y", real=True),
        an=Symbol("a", nonnegative=True),
        rn=Symbol("r", nonnegative=True),
        wn=Symbol("w", nonnegative=True),
        pp=Symbol("p", positive=True),
        g_=Wild("g"),
    )
    gm = ns["gamma"]
    ns.update(
        ag=Wild("a", exclude=(gm,)),
        bg=Wild("b", exclude=(gm,)),
        cg=Wild("c", exclude=(gm,)),
    )
    d1 = [f(x), f(x).diff(x), f(x).diff(x, 2)]
    ns.update(
        a3=Wild("a3", exclude=d1),
        b3=Wild("b3", exclude=d1),
        c3=Wild("c3", exclude=d1),
    )
    return ns


def norm(M, v):
    """A comparable form of a result: match dicts as sorted pairs and their
    insertion order, expressions by srepr."""
    s = M.srepr

    def one(w):
        if isinstance(w, M.Basic):
            return s(w)
        if isinstance(w, type):
            return w.__name__
        return repr(w)

    if v is None:
        return "None"
    if isinstance(v, dict):
        items = [(one(k), one(w)) for k, w in v.items()]
        return ("dict", sorted(items), [k for k, _ in items])
    if isinstance(v, (set, frozenset)):
        return ("set", sorted(one(w) for w in v))
    if isinstance(v, (tuple, list)):
        return (type(v).__name__, [norm(M, w) for w in v])
    return one(v)


_NS = {}


def run(M, src):
    if M not in _NS:
        _NS[M] = namespace(M)
    try:
        v = eval(src, dict(_NS[M]))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"
    return norm(M, v)


@pytest.mark.parametrize("src", ALL)
def test_same_as_sympy(src):
    expected = run(sympy, src)
    assert not str(expected).startswith("ERR") or src in ERRORS, expected
    assert run(sympy_bela, src) == expected


@pytest.mark.parametrize("src", RANDOM)
def test_random_patterns(src):
    assert run(sympy_bela, src) == run(sympy, src)


# Wild matching against Poly operands.
POLY_MATCH = [
    "(I*Poly(x, x)).match(I*p)",
    "Poly(2*x).match(2*p)",
    "Poly(x**2 + x).match(x*p)",
    "Poly(x**2 + x, x).match(p*x**2 + q*x)",
    "Poly(x*y, x).match(p*y)",
]


def poly_match(M, src):
    x, y = M.symbols("x y")
    ns = {"Poly": M.Poly, "I": M.I, "x": x, "y": y, "p": M.Wild("p"), "q": M.Wild("q")}
    try:
        r = eval(src, ns)
        return repr(
            None if r is None else sorted((str(k), M.srepr(v)) for k, v in r.items())
        )
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", POLY_MATCH)
def test_poly_match_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: poly_match(sympy, src))
    assert poly_match(sympy_bela, src) == expected
