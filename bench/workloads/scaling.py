"""Scaling workloads: expensive operations swept over a growing size ``n``.

Each case is source code executed after ``from <engine> import *`` with the
symbols in ``SETUP`` defined and the size bound to ``n``; it must bind
``result``. Code before a ``#timed`` line is untimed preparation. ``just bench-scaling`` (just/benchmarks/bench_scaling.py) runs every size in
ascending order in one process per engine, each size after ``clear_cache()``,
stops an engine at the first size over the per-size budget, fits the growth
exponent of time against ``n`` and checks that both engines' results agree
(``srepr``) at every size both finish.

Sizes are chosen so the smallest is cheap for both engines and the largest
is well beyond what SymPy finishes in a few seconds. Families whose cost is
inherently exponential in ``n`` (Groebner bases of growing systems,
determinants by cofactor-like swell, nested radicals) are marked so the
report labels their fitted exponent as a local slope only.
"""

from __future__ import annotations

SETUP = """
x, y, z, t, a, b, c = symbols('x y z t a b c')
"""


# name -> (family, sizes, source, exponential?)
CASES: dict[str, tuple[str, list[int], str, bool]] = {
    # --- expansion / polynomial arithmetic ---
    "expand_dense_pow": (
        "expand",
        [4, 8, 12, 16, 24, 32, 48, 64],
        "result = expand((x + y + z + 1)**n)",
        False,
    ),
    "expand_dense_product": (
        "expand",
        [2, 4, 6, 8, 12, 16, 24, 32],
        "result = expand((x + 2*y - 3*z + 1)**n * (x - y + z - 2)**n)",
        False,
    ),
    "expand_sparse_many_vars": (
        "expand",
        [4, 8, 12, 16, 24, 32, 48],
        "xs = symbols('v0:%d' % n)\nresult = expand((sum(xs) + 1)**3)",
        False,
    ),
    "factor_univariate_cyclotomic": (
        "factor",
        [12, 24, 48, 96, 144, 240, 360, 720],
        "result = factor(x**n - 1)",
        False,
    ),
    "factor_univariate_linear_product": (
        "factor",
        [5, 10, 15, 20, 30, 40, 60],
        "result = factor(expand(prod(x - i for i in range(1, n + 1))))",
        False,
    ),
    "factor_bivariate_dense": (
        "factor",
        [1, 2, 3, 4, 6, 8, 10],
        "result = factor(expand((x**2 + y + 1)**n * (x*y - 2)**n * (x + y**2 - 3)))",
        False,
    ),
    "factor_sparse_chain": (
        "factor",
        [2, 3, 4, 5, 6, 8, 10],
        "xs = symbols('v0:%d' % (n + 1))\nresult = factor(expand(prod(xs[i] + xs[i + 1] + 1 for i in range(n))))",
        False,
    ),
    "gcd_dense_trivariate": (
        "gcd",
        [1, 2, 3, 4, 5, 6, 8],
        (
            "g = expand((x + y + z + 1)**n)\n"
            "result = gcd(expand(g*(x - y + 2)**n), expand(g*(x + 2*y - z)**n))"
        ),
        False,
    ),
    "gcd_sparse_many_vars": (
        "gcd",
        [2, 4, 6, 8, 12, 16, 24],
        (
            "xs = symbols('v0:%d' % n)\n"
            "g = sum(xs[i]*xs[(i + 1) % n] for i in range(n)) + 1\n"
            "result = gcd(expand(g*(sum(xs) + 2)), expand(g*(xs[0] - xs[-1] + 3)))"
        ),
        False,
    ),
    "cancel_dense_bivariate": (
        "cancel",
        [1, 2, 3, 4, 6, 8, 10],
        (
            "g = expand((x + y + 1)**n * (x - 2*y)**n)\n"
            "result = cancel(expand(g*(x**2 + y)**n) / expand(g*(x + y**2 + 3)**n))"
        ),
        False,
    ),
    "together_partial_sum": (
        "cancel",
        [5, 10, 20, 40, 80, 160],
        "result = together(sum(1/(x + i) for i in range(1, n + 1)))",
        False,
    ),
    "groebner_katsura": (
        "groebner",
        [2, 3, 4, 5],
        (
            "us = symbols('u0:%d' % (n + 1))\n"
            "U = lambda i: us[abs(i)] if abs(i) <= n else 0\n"
            "eqs = [sum(U(l)*U(m - l) for l in range(-n, n + 1)) - U(m) for m in range(n)]\n"
            "eqs.append(sum(U(l) for l in range(-n, n + 1)) - 1)\n"
            "result = groebner(eqs, *us, order='grevlex')"
        ),
        True,
    ),
    "groebner_linear_quadratic": (
        "groebner",
        [2, 3, 4, 5, 6],
        (
            "us = symbols('u0:%d' % n)\n"
            "eqs = [us[i]**2 + us[(i + 1) % n] - (i + 1) for i in range(n)]\n"
            "result = groebner(eqs, *us, order='grevlex')"
        ),
        True,
    ),
    # --- simplification ---
    "simplify_trig_sum": (
        "simplify",
        [1, 2, 4, 8, 16],
        "result = simplify(sum((sin(k*x)**2 + cos(k*x)**2)*x**k for k in range(1, n + 1)))",
        False,
    ),
    "trigsimp_sum": (
        "simplify",
        [1, 2, 4, 8, 16, 32],
        "result = trigsimp(sum(sin(k*x)**2*y**k + cos(k*x)**2*y**k for k in range(1, n + 1)))",
        False,
    ),
    "radsimp_sum_sqrt": (
        "simplify",
        [2, 3, 4, 5],
        "result = radsimp(1/sum(sqrt(prime(i)) for i in range(1, n + 1)))",
        True,
    ),
    "simplify_rational_sum": (
        "simplify",
        [2, 4, 8, 16, 32],
        "result = simplify(sum(1/((x + i)*(x + i + 1)) for i in range(n)))",
        False,
    ),
    # --- solving ---
    "simplify_rational_trig": (
        "simplify",
        [2, 4, 8, 12, 16],
        "result = simplify(sum((sin(x)**2 + k*cos(x)**2)/(sin(x)**2 + cos(x)**2 + k) for k in range(1, n + 1)))",
        False,
    ),
    "linsolve_dense_int": (
        "solve",
        [4, 8, 16, 24, 32, 48, 64],
        (
            "xs = symbols('v0:%d' % n)\n"
            "eqs = [sum(((i*7 + j*3) % 11 - 5 + (i == j)*20)*xs[j] for j in range(n)) - i for i in range(n)]\n"
            "result = linsolve(eqs, xs)"
        ),
        False,
    ),
    "linsolve_tridiag_symbolic": (
        "solve",
        [2, 4, 8, 12, 16, 24],
        (
            "xs = symbols('v0:%d' % n)\n"
            "eqs = [a*xs[i] + (xs[i - 1] if i else 0) + (xs[i + 1] if i + 1 < n else 0) - 1 for i in range(n)]\n"
            "result = linsolve(eqs, xs)"
        ),
        False,
    ),
    "solve_linear_symbolic": (
        "solve",
        [2, 3, 4, 5, 6],
        (
            "xs = symbols('v0:%d' % n)\n"
            "eqs = [sum((a + i - j if i != j else b)*xs[j] for j in range(n)) - i for i in range(n)]\n"
            "result = solve(eqs, xs, dict=True)"
        ),
        False,
    ),
    "nonlinsolve_chain": (
        "solve",
        [1, 2, 3, 4],
        (
            "xs = symbols('v0:%d' % (n + 1))\n"
            "eqs = [xs[i]**2 - xs[i + 1] - 1 for i in range(n)] + [xs[n] - 3]\n"
            "result = nonlinsolve(eqs, list(xs))"
        ),
        True,
    ),
    "nonlinsolve_product_chain": (
        "solve",
        [2, 3, 4, 6, 8],
        (
            "xs = symbols('v0:%d' % n)\n"
            "eqs = [xs[i]*xs[i + 1] - (i + 2) for i in range(n - 1)] + [xs[0] + xs[n - 1] - 3]\n"
            "result = nonlinsolve(eqs, list(xs))"
        ),
        True,
    ),
    "solve_poly_system_chain": (
        "solve",
        [2, 4, 6, 8, 10],
        (
            "xs = symbols('v0:%d' % n)\n"
            "eqs = [xs[i]**2 + xs[i + 1] - 2 for i in range(n - 1)] + [xs[n - 1] - 1]\n"
            "result = solve_poly_system(eqs, *xs)"
        ),
        True,
    ),
    # --- differential equations ---
    "dsolve_system_triangular": (
        "ode",
        [2, 4, 8, 12, 16, 24],
        (
            "fs = [Function('f%d' % i) for i in range(n)]\n"
            "eqs = [Eq(fs[i](t).diff(t), (i + 1)*fs[i](t) + fs[i + 1](t)) for i in range(n - 1)]"
            " + [Eq(fs[n - 1](t).diff(t), n*fs[n - 1](t))]\n"
            "result = dsolve(eqs)"
        ),
        False,
    ),
    # --- summation ---
    "summation_power": (
        "summation",
        [2, 4, 8, 16, 32, 64],
        "k, m = symbols('k m', integer=True, positive=True)\n#timed\nresult = summation(k**n, (k, 1, m))",
        False,
    ),
    "summation_telescoping": (
        "summation",
        [2, 3, 4, 6, 8, 10, 12, 16, 24, 32, 48, 64],
        "k = symbols('k', integer=True, positive=True)\n#timed\nresult = summation(1/prod(k + i for i in range(n)), (k, 1, oo))",
        False,
    ),
    # --- integration ---
    "integrate_rational_partial": (
        "integrate",
        [2, 4, 6, 8, 10, 12, 16],
        "result = integrate(x**2/prod(x + i for i in range(1, n + 1)), x)",
        False,
    ),
    "integrate_rational_quadratics": (
        "integrate",
        [2, 4, 6, 8, 10, 12],
        "result = integrate(x/prod(x**2 + i for i in range(1, n + 1)), x)",
        False,
    ),
    # Linear factors and quadratics with irrational roots: irrational
    # residues, log_to_real over EX, casus irreducibilis cubics.
    "integrate_rational_irrational": (
        "integrate",
        [1, 2, 3, 4],
        "result = integrate(1/prod((x + i)*(x**2 + i*x - 1) for i in range(1, n + 1)), x)",
        False,
    ),
    # n=2 is the exact >30-minute case reported after scaling round 3.
    # n=1 supplies a genuinely smaller warm-up, not a substituted target.
    "integrate_rational_cubic_mixed": (
        "integrate",
        [1, 2, 3],
        (
            "den = (x**3 + x**2 + x + 1)*prod(x**3 + (j+1)*x**2 + (j+1)*x - 1 for j in range(1, n))\n"
            "result = integrate((1-x+x**2)/(den*(3*x-3)), x)"
        ),
        False,
    ),
    "integrate_rational_repeated": (
        "integrate",
        [1, 2, 3, 4, 6, 8],
        "result = integrate((x**3 + 1)/((x**2 + 1)**n*(x - 1)**n), x)",
        False,
    ),
    "integrate_risch_poly_exp": (
        "integrate",
        [2, 4, 8, 16, 32, 64],
        "result = integrate(x**n*exp(x), x)",
        False,
    ),
    "integrate_heurisch_poly_trig": (
        "integrate",
        [1, 2, 4, 8, 12, 16],
        "result = integrate(x**n*sin(x)*cos(x), x)",
        False,
    ),
    "integrate_trig_power": (
        "integrate",
        [2, 4, 8, 12, 16, 24],
        "result = integrate(sin(x)**n, x)",
        False,
    ),
    "integrate_meijerg_definite": (
        "integrate",
        [1, 2, 4, 8, 16],
        "result = integrate(x**n*exp(-x**2)*cos(x), (x, 0, oo))",
        False,
    ),
    # --- matrices ---
    "matrix_det_symbolic_poly": (
        "matrix",
        [2, 3, 4, 5, 6, 7, 8],
        "M = Matrix(n, n, lambda i, j: x**((i + j) % 3) + (i - j)*y + 1)\nresult = M.det()",
        False,
    ),
    "matrix_det_generic": (
        "matrix",
        [2, 3, 4, 5, 6, 7],
        "M = Matrix(n, n, lambda i, j: Symbol('m%d_%d' % (i, j)))\nresult = M.det()",
        True,
    ),
    "matrix_inv_symbolic": (
        "matrix",
        [2, 3, 4, 5, 6],
        "M = Matrix(n, n, lambda i, j: (a if i == j else 0) + (1 if abs(i - j) == 1 else 0) + (b if i + j == n - 1 else 0))\nresult = M.inv()",
        False,
    ),
    "matrix_rref_rational": (
        "matrix",
        [4, 8, 12, 16, 24, 32, 48, 64, 96],
        "M = Matrix(n, n + 1, lambda i, j: Rational((i + 2)**2 - 3*j, j + i + 1))\nresult = M.rref()",
        False,
    ),
    "matrix_eigenvals_int": (
        "matrix",
        [2, 3, 4, 6, 8, 12, 16],
        "M = Matrix(n, n, lambda i, j: 2 + i if i == j else (1 if abs(i - j) == 1 else 0))\nresult = M.eigenvals(multiple=True) if n <= 4 else M.charpoly(x).as_expr()",
        False,
    ),
    "matrix_charpoly_symbolic": (
        "matrix",
        [2, 4, 6, 8, 10, 12],
        "M = Matrix(n, n, lambda i, j: (i + 1)*x - j if i <= j else y)\nresult = M.charpoly(t).as_expr()",
        False,
    ),
    "matrix_mul_symbolic": (
        "matrix",
        [2, 4, 8, 12, 16, 24],
        "M = Matrix(n, n, lambda i, j: x**(i % 3) + y*j)\nresult = (M*M)[n - 1, :]",
        False,
    ),
    # --- series / limits ---
    "series_exp_sin": (
        "series",
        [4, 8, 12, 16, 24, 32, 48, 64],
        "result = series(exp(sin(x)), x, 0, n)",
        False,
    ),
    "series_tan": (
        "series",
        [4, 8, 12, 16, 24, 32],
        "result = series(tan(x), x, 0, n)",
        False,
    ),
    "series_log_sqrt": (
        "series",
        [4, 8, 12, 16, 24],
        "result = series(log(1 + sqrt(1 + x)), x, 0, n)",
        False,
    ),
    "limit_taylor_remainder": (
        "limit",
        [2, 4, 6, 8, 12, 16],
        "result = limit((exp(x) - sum(x**k/factorial(k) for k in range(n)))/x**n, x, 0)",
        False,
    ),
    "limit_nested_ratio": (
        "limit",
        [1, 2, 3, 4, 6, 8],
        "result = limit(((1 + 1/x)**x - E)*x * prod(1 + i/x for i in range(1, n + 1)), x, oo)",
        False,
    ),
    # --- tree operations ---
    "diff_nested_tree": (
        "tree",
        [4, 8, 16, 24, 32, 48],
        "e = x\nfor i in range(n):\n    e = sin(e + i*y)*x\n#timed\nresult = diff(e, x)",
        False,
    ),
    "diff_high_order": (
        "tree",
        [2, 4, 8, 12, 16],
        "result = diff(exp(x*y)*sin(x)/(1 + x**2), x, n)",
        False,
    ),
    "subs_expanded_poly": (
        "tree",
        [4, 8, 12, 16, 24, 32],
        "e = expand((x + y + z + 1)**n)\n#timed\nresult = e.subs(x, y + t)",
        False,
    ),
    "subs_many_symbols": (
        "tree",
        [8, 16, 32, 64, 128, 256],
        (
            "xs = symbols('v0:%d' % n)\n"
            "e = sum(xs[i]*xs[(i + 1) % n]**2 for i in range(n))\n#timed\n"
            "result = e.subs({xs[i]: xs[(i + 3) % n] + 1 for i in range(n)})"
        ),
        False,
    ),
    "xreplace_expanded_poly": (
        "tree",
        [8, 16, 24, 32, 48, 64],
        "e = expand((x + y + z + 1)**n)\n#timed\nresult = e.xreplace({x: z, y: t})",
        False,
    ),
    "cse_many_exprs": (
        "codegen",
        [4, 8, 16, 32, 64],
        (
            "exprs = [expand((x + y*i + z)**3)*sin(x + i) + cos(x*y + i)**2 for i in range(n)]\n"
            "result = cse(exprs)"
        ),
        False,
    ),
    "lambdify_big_poly": (
        "codegen",
        [4, 8, 12, 16, 24],
        "f = lambdify([x, y, z], expand((x + y + z + 1)**n))\nresult = Float(f(0.5, 0.25, 0.125), 12)",
        False,
    ),
    # --- printing ---
    "print_str": (
        "printing",
        [8, 16, 24, 32, 48],
        "e = expand((x + y + z + Rational(1, 3))**n)\n#timed\nresult = len(str(e))",
        False,
    ),
    "print_latex": (
        "printing",
        [8, 16, 24, 32, 48],
        "e = expand((x + y + z + Rational(1, 3))**n)\n#timed\nresult = len(latex(e))",
        False,
    ),
    "print_pretty": (
        "printing",
        [4, 8, 12, 16, 24],
        "e = expand((x + y + z + Rational(1, 3))**n)\n#timed\nresult = len(pretty(e))",
        False,
    ),
    "print_ccode": (
        "printing",
        [8, 16, 24, 32, 48],
        "e = expand((x + y + z + Rational(1, 3))**n)\n#timed\nresult = len(ccode(e))",
        False,
    ),
}
