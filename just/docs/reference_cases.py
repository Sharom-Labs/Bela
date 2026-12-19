"""Small, independently specified examples for the initial typed schema rows."""


def integer(n):
    return dict(tag="int", value=str(n))


def rational(n, d):
    return dict(tag="rat", num=str(n), den=str(d))


def symbol(name, **assumptions):
    return dict(tag="symbol", name=name, **assumptions)


def power(base, n):
    return dict(tag="pow", base=base, exp=integer(n))


def add(*terms):
    return dict(tag="add", args=list(terms))


def mul(*terms):
    return dict(tag="mul", args=list(terms))


X = symbol("x")

# Python body, expected stdout, and minimum evidence for the typed C example.
TYPED = {
    'units.convert_to': (
        "from sympy_bela.units import convert_to\nprint(convert_to(36, 'km/h', 'm/s', 'SI'))",
        '10',
        'proved',
    ),
    'calculus.integrate_certified': (
        'print(s.integrate(x, (x, 0, 2)))',
        '2',
        'proved',
    ),
    'algebra.expand': (
        'print(s.expand((x + 1)**2))',
        'x**2 + 2*x + 1',
        'proved',
    ),
    'calculus.diff': (
        'print(s.diff(x**2, x))',
        '2*x',
        'proved',
    ),
    'calculus.integrate': (
        "import sympy_bela as native\nx = native.Symbol('x')\nprint(native.integrate(x**2, x))",
        'x³/3',
        'proved',
    ),
    'calculus.integrate_definite': (
        'print(s.integrate(x, (x, 2, 0)))',
        '-2',
        'proved',
    ),
    'calculus.limit': (
        "print(s.limit(s.sin(x)/x, x, 0, dir='+'))",
        '1',
        'proved',
    ),
    'calculus.series': (
        'print(s.series(s.exp(x), x, 0, 3))',
        '1 + x + x**2/2 + O(x**3)',
        'proved',
    ),
    'calculus.summation': (
        'print(s.summation(x, (x, 1, 3)))',
        '6',
        'unsupported',
    ),
    'core.evaluate': (
        'print(s.Rational(1, 8).evalf(8))',
        '0.12500000',
        'unsupported',
    ),
    'core.subs': (
        'print((x**2).subs(x, 3))',
        '9',
        'unsupported',
    ),
    'matrix.det': (
        'print(s.diag(2, 3).det())',
        '6',
        'proved',
    ),
    'matrix.inv': (
        'print(s.diag(2, 3).inv())',
        'Matrix([[1/2, 0], [0, 1/3]])',
        'proved',
    ),
    'matrix.eigenvals': (
        'print(s.diag(2, 2).eigenvals())',
        '{2: 2}',
        'unsupported',
    ),
    'polys.factor': (
        'from sympy_bela import to_native\nprint(to_native(x**2 - 1).factor())',
        '(x − 1)·(x + 1)',
        'proved',
    ),
    'polys.gcd': (
        'import sympy_bela as native\nprint(native.gcd(12, 18, verified=True))',
        '6',
        'proved',
    ),
    'polys.roots': (
        'print(s.roots(x**2, x))',
        '{0: 2}',
        'proved',
    ),
    'simplify.full_simplify': (
        "from sympy_bela import full_simplify\nx = s.Symbol('x')\nprint(full_simplify(x))",
        'x',
        'proved',
    ),
    'simplify.simplify': (
        'from sympy_bela import to_native\nprint(to_native(x + x).simplify())',
        '2·x',
        'proved',
    ),
    'simplify.trigsimp': (
        "x = s.Symbol('x', real=True)\nprint(s.trigsimp(s.sin(x)**2 + s.cos(x)**2))",
        '1',
        'proved',
    ),
    'solvers.dsolve': (
        "y = s.Function('y')(x)\nprint(s.dsolve(y.diff(x) - 1, y))",
        'Eq(y(x), C1 + x)',
        'proved',
    ),
    'solvers.finite_solve': (
        'domain = s.FiniteSet(0, 1)\nprint(s.solveset(x, x, domain))',
        '{0}',
        'proved',
    ),
    'solvers.linear_solve': (
        "x, y = s.symbols('x y')\nprint(s.linsolve((s.Matrix([[1, 1]]), s.Matrix([2])), (x, y)))",
        '{(2 - y, y)}',
        'proved',
    ),
    'solvers.solve': (
        'print(s.solve(x**2 - 1, x))',
        '[-1, 1]',
        'proved',
    ),
    'solvers.solveset': (
        'print(s.solveset(x**2, x, domain=s.S.Reals))',
        '{0}',
        'proved',
    ),
}

COMPAT_FOR_TYPED = {
    "algebra.expand": "sympy.core.function.expand",
    "calculus.diff": "sympy.core.function.diff",
    "calculus.limit": "sympy.series.limits.limit",
    "simplify.trigsimp": "sympy.simplify.trigsimp.trigsimp",
    "solvers.solve": "sympy.solvers.solvers.solve",
    "solvers.solveset": "sympy.solvers.solveset.solveset",
    "solvers.dsolve": "sympy.solvers.ode.ode.dsolve",
}
