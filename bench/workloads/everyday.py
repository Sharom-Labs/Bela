"""Everyday SymPy workloads at realistic sizes, run identically on bela and SymPy.

Each case is source code executed after ``from <engine> import *`` with the
symbols below defined; it must bind ``result``. ``just bench-workloads``
(just/benchmarks/bench_workloads.py) runs each case in a fresh process per engine and
compares ``str(result)`` across engines, so a case doubles as a check that
both engines agree.
"""

from __future__ import annotations

SETUP = """
x, y, z, t, a, b, c, n, k = symbols('x y z t a b c n k')
f = Function('f')
"""

# name -> (category, source)
CASES: dict[str, tuple[str, str]] = {
    # --- expansion and rational functions ---
    "expand_trinomial_pow": ("expand", "result = expand((x + y + z + 1)**12)"),
    "expand_product": ("expand", "result = expand((x + 2*y - 3)**10 * (x - y + z)**8)"),
    "expand_trig": ("expand", "result = expand_trig(sin(5*x + 3*y)) "),
    "cancel_rational": (
        "rational",
        (
            "p = expand((x + y)**6 * (x - 2*y + 1)**4); q = expand((x + y)**3 * (x**2 + y + 1)**2)\n"
            "result = cancel(p / q)"
        ),
    ),
    "apart_rational": (
        "rational",
        "result = apart((3*x**5 + 2*x + 1)/((x - 1)**3*(x**2 + 1)*(x + 2)**2), x)",
    ),
    "together_sum": (
        "rational",
        "result = together(sum(1/(x + i) for i in range(1, 9)))",
    ),
    # --- factorization and polynomials ---
    "factor_univariate": ("factor", "result = factor(x**24 - 1)"),
    "factor_multivariate": (
        "factor",
        "result = factor(expand((x**2 + y + 1)**3 * (x*y - z)**2 * (x + y + z + 2)))",
    ),
    "factor_dense_int": (
        "factor",
        "result = factor(expand(prod(x - i for i in range(1, 16))))",
    ),
    "poly_gcd": (
        "polys",
        (
            "g = expand((x + y + 2*z)**5 * (x - y)**3)\n"
            "result = gcd(expand(g * (x**3 + y*z + 1)**2), expand(g * (x*y - z**2 + 3)**2))"
        ),
    ),
    "groebner_small": (
        "polys",
        "result = groebner([x**2 + y*z - 2, x*z + y**2 - 3, x*y + z**2 - 5], x, y, z, order='lex')",
    ),
    "resultant": (
        "polys",
        "result = resultant(x**6 + y*x**3 + 2*y**2 - 1, x**4 - y**3*x + y, x)",
    ),
    "sqf_list": (
        "polys",
        "result = sqf_list(expand((x - 1)**4 * (x + 2)**3 * (x**2 + 3)**2))",
    ),
    # --- simplification ---
    "simplify_trig": (
        "simplify",
        "result = simplify((sin(x)**4 - cos(x)**4)/(sin(x)**2 - cos(x)**2) + tan(x)*cos(x))",
    ),
    "simplify_rational": (
        "simplify",
        "result = simplify((x**3 + x**2 - x - 1)/(x**2 + 2*x + 1) + (y**2 - 1)/(y - 1))",
    ),
    "simplify_exp_log": (
        "simplify",
        "result = simplify(exp(2*log(x)) + log(exp(y)) - sqrt(x**2))",
    ),
    "trigsimp": (
        "simplify",
        "result = trigsimp(sin(x)*cos(y) + cos(x)*sin(y) + 2*sin(x)**2 + 2*cos(x)**2)",
    ),
    "radsimp": ("simplify", "result = radsimp(1/(sqrt(2) + sqrt(3) + sqrt(5)))"),
    # --- solving ---
    "solve_quartic": ("solve", "result = solve(x**4 - 5*x**2 + 3*x + 1, x)"),
    "solve_linear_system": (
        "solve",
        "result = solve([a*x + b*y + z - 1, x - c*y + 2*z - a, b*x + y - z - c], [x, y, z], dict=True)",
    ),
    "solve_poly_system": (
        "solve",
        "result = solve([x**2 + y**2 - 5, x*y - 2], [x, y], dict=True)",
    ),
    "solveset_trig": (
        "solve",
        "result = solveset(sin(x) - Rational(1, 2), x, S.Reals)",
    ),
    "dsolve_linear2": (
        "solve",
        "result = dsolve(f(x).diff(x, 2) + 3*f(x).diff(x) + 2*f(x) - exp(x)*sin(x), f(x))",
    ),
    "rsolve_linear": (
        "solve",
        "y_ = Function('y_')\nresult = rsolve(y_(n + 2) - 5*y_(n + 1) + 6*y_(n) - n, y_(n))",
    ),
    # --- calculus ---
    "diff_nested": (
        "calculus",
        "result = diff(exp(sin(x*y))*log(x**2 + y**2)/(1 + x*y), x, 3, y, 2)",
    ),
    "integrate_poly_trig": ("integrate", "result = integrate(x**3*exp(x)*sin(x), x)"),
    "integrate_rational": (
        "integrate",
        "result = integrate((x**3 + 2*x + 1)/(x**4 - 1), x)",
    ),
    "integrate_quartic_denominator": (
        "integrate",
        "result = integrate(1/(x**4 + 1), x)",
    ),
    "integrate_definite": (
        "integrate",
        "result = integrate(exp(-x**2)*x**4, (x, -oo, oo))",
    ),
    "integrate_sqrt": ("integrate", "result = integrate(sqrt(1 - x**2)*x**2, x)"),
    "series_exp_sin": ("series", "result = series(exp(sin(x)), x, 0, 12)"),
    "series_tan_log": ("series", "result = series(tan(x)*log(1 + x), x, 0, 10)"),
    "limit_basic": (
        "limit",
        "result = [limit(sin(x)/x, x, 0), limit((1 + 1/x)**x, x, oo), limit((cos(x) - 1)/x**2, x, 0)]",
    ),
    "limit_gruntz": (
        "limit",
        "result = limit(x*(sqrt(x**2 + 1) - x), x, oo) + limit(exp(x)*(exp(1/x - exp(-x)) - exp(1/x)), x, oo)",
    ),
    "summation_poly": ("calculus", "result = summation(k**4 + 3*k**2, (k, 1, n))"),
    # --- matrices ---
    "matrix_det_symbolic": (
        "matrix",
        "M = Matrix(5, 5, lambda i, j: symbols('m%d%d' % (i, j)))\nresult = M.det()",
    ),
    "matrix_inverse_symbolic": (
        "matrix",
        "M = Matrix([[a, b, 1, 0], [c, a, b, 1], [1, c, a, b], [0, 1, c, a]])\nresult = simplify(M.inv()[0, :])",
    ),
    "matrix_eigenvals": (
        "matrix",
        "M = Matrix([[2, 1, 0, 0], [1, 3, 1, 0], [0, 1, 4, 1], [0, 0, 1, 5]])\nresult = M.eigenvals()",
    ),
    "matrix_rref_rational": (
        "matrix",
        "M = Matrix(8, 9, lambda i, j: Rational((i + 2)**2 - 3*j, j + i + 1))\nresult = M.rref()",
    ),
    "matrix_charpoly": (
        "matrix",
        "M = Matrix(6, 6, lambda i, j: (i + 1)*x - j if i <= j else y)\nresult = M.charpoly(t).as_expr()",
    ),
    "matrix_mul_symbolic": (
        "matrix",
        "M = Matrix(6, 6, lambda i, j: x**i + y*j)\nresult = (M*M*M)[0, :]",
    ),
    # --- printing and evaluation ---
    "print_latex": (
        "printing",
        "e = integrate(x**3*exp(x)*sin(x), x) + Sum(1/k**2, (k, 1, oo))\nresult = [latex(e)]*1 + [latex(expand((x + y + 1)**8))]",
    ),
    "print_str_repr": (
        "printing",
        "e = expand((x + y*sin(z) + Rational(1, 3))**9)\nresult = [len(str(e)), len(srepr(e))]",
    ),
    "print_pretty": (
        "printing",
        "result = pretty(Integral(sqrt(x**2 + 1)/(x + 1), (x, 0, 1)) + Matrix([[x, y], [z, t]]).det())",
    ),
    "evalf_constants": (
        "evalf",
        "result = [N(pi, 500), N(E**pi - pi, 300), N(sqrt(2) + log(3), 300)]",
    ),
    "nsimplify_evalf": (
        "evalf",
        "result = [nsimplify(0.4142135623730951), N(zeta(3), 60), N(gamma(Rational(1, 3)), 60)]",
    ),
    "subs_numeric": (
        "evalf",
        "e = expand((x + y + z)**8)\nresult = sum(e.subs({x: i, y: i + 1, z: Rational(1, i)}) for i in range(1, 20))",
    ),
}
