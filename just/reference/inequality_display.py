"""Reviewed WANT edits for increasing inequality display (#514).

Every example retains its original source and exact upstream WANT. See
``docs/known-differences.md`` (Ordering relations in plain-text display).
"""

# The four ordering classes publish the same walkthrough.
_ORDERING_CLASS_EXAMPLES = [
    (
        "e\n",
        "x >= 1\n",
        "1 <= x\n",
    ),
    (
        "for f in [Ge, Gt, Le, Lt]:  # convenience wrappers\n    print(f(x, 2))\n",
        "x >= 2\nx > 2\nx <= 2\nx < 2\n",
        "2 <= x\n2 < x\nx <= 2\nx < 2\n",
    ),
    (
        "x >= 2\n",
        "x >= 2\n",
        "2 <= x\n",
    ),
    (
        'Rel(x, 1, ">")\n',
        "x > 1\n",
        "1 < x\n",
    ),
    (
        'Relational(x, 1, ">")\n',
        "x > 1\n",
        "1 < x\n",
    ),
    (
        "StrictGreaterThan(x, 1)\n",
        "x > 1\n",
        "1 < x\n",
    ),
    (
        "GreaterThan(x, 1)\n",
        "x >= 1\n",
        "1 <= x\n",
    ),
    (
        "1 < x\n",
        "x > 1\n",
        "1 < x\n",
    ),
    # #514 made order-only chains valid, not chains that use == or !=.
    (
        "e != x < 1  # expecting False\n",
        "x < 1\n",
        "Traceback (most recent call last):\n...\n"
        "TypeError: Structural equality, identity and membership cannot be linked to a symbolic inequality. "
        "Use ask(0 < x, x < 1) to query whether inequalities hold.\n",
    ),
    (
        "e = x < y < z\n",
        "Traceback (most recent call last):\n...\n"
        "TypeError: symbolic boolean expression has no truth value.\n",
        "",
    ),
    (
        "e\n",
        "(x < y) & (y < z)\n",
        "x < y < z\n",
    ),
    (
        "(x < y) & (y < z)\n",
        "(x < y) & (y < z)\n",
        "x < y < z\n",
    ),
]

DOCTEST_EDITS = {
    "sympy.core.relational.GreaterThan": _ORDERING_CLASS_EXAMPLES,
    "sympy.core.relational.LessThan": _ORDERING_CLASS_EXAMPLES,
    "sympy.core.relational.StrictGreaterThan": _ORDERING_CLASS_EXAMPLES,
    "sympy.core.relational.StrictLessThan": _ORDERING_CLASS_EXAMPLES,
    "sympy.concrete.delta.deltasummation": [
        (
            "deltasummation(KroneckerDelta(i, k), (k, 0, oo))\n",
            "Piecewise((1, i >= 0), (0, True))\n",
            "Piecewise((1, 0 <= i), (0, True))\n",
        ),
        (
            "deltasummation(KroneckerDelta(i, k), (k, 1, 3))\n",
            "Piecewise((1, (i >= 1) & (i <= 3)), (0, True))\n",
            "Piecewise((1, 1 <= i <= 3), (0, True))\n",
        ),
    ],
    "sympy.concrete.products.Product.reverse_order": [
        (
            "simplify(Pr.rewrite(gamma))\n",
            "Piecewise((gamma(b + 1)/gamma(a), b > -1), ((-1)**(-a + b + 1)*gamma(1 - a)/gamma(-b), True))\n",
            "Piecewise((gamma(b + 1)/gamma(a), -1 < b), ((-1)**(-a + b + 1)*gamma(1 - a)/gamma(-b), True))\n",
        ),
        (
            "simplify(P.rewrite(gamma))\n",
            "Piecewise((gamma(b + 1)/gamma(a), a > 0), ((-1)**(-a + b + 1)*gamma(1 - a)/gamma(-b), True))\n",
            "Piecewise((gamma(b + 1)/gamma(a), 0 < a), ((-1)**(-a + b + 1)*gamma(1 - a)/gamma(-b), True))\n",
        ),
    ],
    "sympy.core.relational.Relational.canonical": [
        (
            "(-y < x).canonical\n",
            "x > -y\n",
            "-y < x\n",
        ),
    ],
    "sympy.core.relational.Relational.negated": [
        (
            "_.negated\n",
            "x >= 1\n",
            "1 <= x\n",
        ),
    ],
    "sympy.core.relational.Relational.reversed": [
        (
            "_.reversed\n",
            "1 > x\n",
            "x < 1\n",
        ),
    ],
    "sympy.core.relational.Relational.reversedsign": [
        (
            "_.reversedsign\n",
            "-x > -1\n",
            "-1 < -x\n",
        ),
    ],
    "sympy.functions.elementary.piecewise.Piecewise": [
        (
            "Piecewise((1, folded_cond))\n",
            "Piecewise((1, ITE(x < 0, y > 2, y > 3)))\n",
            "Piecewise((1, ITE(x < 0, 2 < y, 3 < y)))\n",
        ),
        (
            "piecewise_fold(_)\n",
            "Piecewise((1, ((x >= 0) | (y > 2)) & ((y > 3) | (x < 0))))\n",
            "Piecewise((1, ((0 <= x) | (2 < y)) & ((3 < y) | (x < 0))))\n",
        ),
    ],
    "sympy.functions.elementary.piecewise.Piecewise.eval": [
        (
            "Piecewise(*args)\n",
            "Piecewise((1, x > 1), (2, True))\n",
            "Piecewise((1, 1 < x), (2, True))\n",
        ),
    ],
    "sympy.functions.elementary.piecewise.piecewise_exclusive": [
        (
            "piecewise_exclusive(p)\n",
            "Piecewise((0, x < 0), (1/2, Eq(x, 0)), (1, x > 0))\n",
            "Piecewise((0, x < 0), (1/2, Eq(x, 0)), (1, 0 < x))\n",
        ),
        (
            "piecewise_exclusive(Piecewise((2, x > 1)))\n",
            "Piecewise((2, x > 1), (nan, x <= 1))\n",
            "Piecewise((2, 1 < x), (nan, x <= 1))\n",
        ),
        (
            "piecewise_exclusive(Piecewise((2, x > 1)), skip_nan=True)\n",
            "Piecewise((2, x > 1))\n",
            "Piecewise((2, 1 < x))\n",
        ),
    ],
    "sympy.functions.special.bsplines.bspline_basis_set": [
        (
            "splines\n",
            "[Piecewise((x**2/2, (x >= 0) & (x <= 1)),\n           (-x**2 + 3*x - 3/2, (x >= 1) & (x <= 2)),\n           (x**2/2 - 3*x + 9/2, (x >= 2) & (x <= 3)),\n           (0, True)),\nPiecewise((x**2/2 - x + 1/2, (x >= 1) & (x <= 2)),\n          (-x**2 + 5*x - 11/2, (x >= 2) & (x <= 3)),\n          (x**2/2 - 4*x + 8, (x >= 3) & (x <= 4)),\n          (0, True))]\n",
            "[Piecewise((x**2/2, 0 <= x <= 1), (-x**2 + 3*x - 3/2, 1 <= x <= 2), (x**2/2 - 3*x + 9/2, 2 <= x <= 3), (0, True)), Piecewise((x**2/2 - x + 1/2, 1 <= x <= 2), (-x**2 + 5*x - 11/2, 2 <= x <= 3), (x**2/2 - 4*x + 8, 3 <= x <= 4), (0, True))]\n",
        ),
    ],
    "sympy.functions.special.bsplines.interpolating_spline": [
        (
            "interpolating_spline(1, x, [1, 2, 4, 7], [3, 6, 5, 7])\n",
            "Piecewise((3*x, (x >= 1) & (x <= 2)),\n        (7 - x/2, (x >= 2) & (x <= 4)),\n        (2*x/3 + 7/3, (x >= 4) & (x <= 7)))\n",
            "Piecewise((3*x, 1 <= x <= 2), (7 - x/2, 2 <= x <= 4), (2*x/3 + 7/3, 4 <= x <= 7))\n",
        ),
        (
            "interpolating_spline(3, x, [-2, 0, 1, 3, 4], [4, 2, 1, 1, 3])\n",
            "Piecewise((7*x**3/117 + 7*x**2/117 - 131*x/117 + 2, (x >= -2) & (x <= 1)),\n        (10*x**3/117 - 2*x**2/117 - 122*x/117 + 77/39, (x >= 1) & (x <= 4)))\n",
            "Piecewise((7*x**3/117 + 7*x**2/117 - 131*x/117 + 2, -2 <= x <= 1), (10*x**3/117 - 2*x**2/117 - 122*x/117 + 77/39, 1 <= x <= 4))\n",
        ),
    ],
    "sympy.functions.special.singularity_functions.SingularityFunction": [
        (
            "SingularityFunction(x, 4, 5).rewrite(Piecewise)\n",
            "Piecewise(((x - 4)**5, x >= 4), (0, True))\n",
            "Piecewise(((x - 4)**5, 4 <= x), (0, True))\n",
        ),
    ],
    "sympy.integrals.integrals.integrate": [
        (
            "integrate(x**a*exp(-x), (x, 0, oo)) # same as conds='piecewise'\n",
            "Piecewise((gamma(a + 1), re(a) > -1),\n    (Integral(x**a*exp(-x), (x, 0, oo)), True))\n",
            "Piecewise((gamma(a + 1), -1 < re(a)), (Integral(x**a*exp(-x), (x, 0, oo)), True))\n",
        ),
        (
            "integrate(x**a*exp(-x), (x, 0, oo), conds='separate')\n",
            "(gamma(a + 1), re(a) > -1)\n",
            "(gamma(a + 1), -1 < re(a))\n",
        ),
    ],
    "sympy.integrals.laplace.laplace_transform": [
        (
            "laplace_transform(t**a, t, s)\n",
            "(gamma(a + 1)/(s*s**a), 0, re(a) > -1)\n",
            "(gamma(a + 1)/(s*s**a), 0, -1 < re(a))\n",
        ),
    ],
    "sympy.parsing.mathematica.parse_mathematica": [
        (
            'parse_mathematica("f[x_, 3] := x^3 /; x > 0")\n',
            "SetDelayed(f(Pattern(x, Blank()), 3), Condition(x**3, x > 0))\n",
            "SetDelayed(f(Pattern(x, Blank()), 3), Condition(x**3, 0 < x))\n",
        ),
    ],
    "sympy.physics.continuum_mechanics.beam.Beam": [
        (
            "b.deflection().rewrite(Piecewise)\n",
            "(7*x - Piecewise((x**3, x >= 0), (0, True))/2\n     - 3*Piecewise(((x - 4)**3, x >= 4), (0, True))/2\n     + Piecewise(((x - 2)**4, x >= 2), (0, True))/4)/(E*I)\n",
            "(7*x - Piecewise((x**3, 0 <= x), (0, True))/2 - 3*Piecewise(((x - 4)**3, 4 <= x), (0, True))/2 + Piecewise(((x - 2)**4, 2 <= x), (0, True))/4)/(E*I)\n",
        ),
    ],
    "sympy.sets.sets.Set.contains": [
        (
            "Interval(0, 1).contains(x)\n",
            "(0 <= x) & (x <= 1)\n",
            "0 <= x <= 1\n",
        ),
    ],
    "sympy.solvers.inequalities._solve_inequality": [
        (
            "f(-x - 6 < x, x)\n",
            "x > -3\n",
            "-3 < x\n",
        ),
        (
            "f(x**2 - 4 < 0, x)\n",
            "(-2 < x) & (x < 2)\n",
            "-2 < x < 2\n",
        ),
    ],
    "sympy.solvers.inequalities.reduce_abs_inequalities": [
        (
            "reduce_abs_inequalities([(Abs(3*x - 5) - 7, '<'),\n(Abs(x + 25) - 13, '>')], x)\n",
            "(-2/3 < x) & (x < 4) & (((-oo < x) & (x < -38)) | ((-12 < x) & (x < oo)))\n",
            "(-2/3 < x) & (x < 4) & ((-oo < x < -38) | (-12 < x < oo))\n",
        ),
        (
            "reduce_abs_inequalities([(Abs(x - 4) + Abs(3*x - 5) - 7, '<')], x)\n",
            "(1/2 < x) & (x < 4)\n",
            "1/2 < x < 4\n",
        ),
    ],
    "sympy.solvers.inequalities.reduce_abs_inequality": [
        (
            "reduce_abs_inequality(Abs(x - 5) - 3, '<', x)\n",
            "(2 < x) & (x < 8)\n",
            "2 < x < 8\n",
        ),
        (
            "reduce_abs_inequality(Abs(x + 2)*3 - 13, '<', x)\n",
            "(-19/3 < x) & (x < 7/3)\n",
            "-19/3 < x < 7/3\n",
        ),
    ],
    "sympy.solvers.inequalities.reduce_inequalities": [
        (
            "reduce_inequalities(0 <= x + 3, [])\n",
            "(-3 <= x) & (x < oo)\n",
            "-3 <= x < oo\n",
        ),
        (
            "reduce_inequalities(0 <= x + y*2 - 1, [x])\n",
            "(x < oo) & (x >= 1 - 2*y)\n",
            "1 - 2*y <= x < oo\n",
        ),
    ],
    "sympy.solvers.inequalities.reduce_rational_inequalities": [
        (
            "reduce_rational_inequalities([[y + 2 > 0]], y)\n",
            "(-2 < y) & (y < oo)\n",
            "-2 < y < oo\n",
        ),
    ],
    "sympy.solvers.inequalities.solve_univariate_inequality": [
        (
            "solve_univariate_inequality(x**2 >= 4, x)\n",
            "((2 <= x) & (x < oo)) | ((-oo < x) & (x <= -2))\n",
            "(2 <= x < oo) | (-oo < x <= -2)\n",
        ),
    ],
    "sympy.solvers.simplex._primal_dual": [
        (
            "_primal_dual(m, False)  # last condition is 2*x1 >= -2\n",
            "((x2 - 3*x3,\n    [-3*x1 - 2*x2 + 4*x3 >= -2, 2*x1 >= -2]),\n(-2*y1 - 2*y2,\n    [-3*y1 + 2*y2 <= 0, -2*y1 <= 1, 4*y1 <= -3]))\n",
            "((x2 - 3*x3, [-2 <= -3*x1 - 2*x2 + 4*x3, -2 <= 2*x1]), (-2*y1 - 2*y2, [-3*y1 + 2*y2 <= 0, -2*y1 <= 1, 4*y1 <= -3]))\n",
        ),
        (
            "_primal_dual(m)  # condition now x1 >= -1\n",
            "((x2 - 3*x3,\n    [-3*x1 - 2*x2 + 4*x3 >= -2, x1 >= -1]),\n(-2*y1 - 2*y2,\n    [-3*y1 + 2*y2 <= 0, -2*y1 <= 1, 4*y1 <= -3]))\n",
            "((x2 - 3*x3, [-2 <= -3*x1 - 2*x2 + 4*x3, -1 <= x1]), (-2*y1 - 2*y2, [-3*y1 + 2*y2 <= 0, -2*y1 <= 1, 4*y1 <= -3]))\n",
        ),
        (
            "_primal_dual(m.T)\n",
            "((-2*x1 - 2*x2,\n    [-3*x1 + 2*x2 >= 0, -2*x1 >= 1, 4*x1 >= -3]),\n(y2 - 3*y3,\n    [-3*y1 - 2*y2 + 4*y3 <= -2, y1 <= -1]))\n",
            "((-2*x1 - 2*x2, [0 <= -3*x1 + 2*x2, 1 <= -2*x1, -3 <= 4*x1]), (y2 - 3*y3, [-3*y1 - 2*y2 + 4*y3 <= -2, y1 <= -1]))\n",
        ),
    ],
    "sympy.solvers.simplex._simplex": [
        (
            "[i >= j for i, j in zip(A*X, B)]\n",
            "[2*x + y >= 4]\n",
            "[4 <= 2*x + y]\n",
        ),
    ],
    "sympy.solvers.solveset._solve_exponential": [
        (
            "solve_expo(a**x - b**x, 0, x, S.Reals)  # solvable but incorrect assumptions\n",
            "ConditionSet(x, (a > 0) & (b > 0), {0})\n",
            "ConditionSet(x, (0 < a) & (0 < b), {0})\n",
        ),
    ],
    "sympy.stats.crv_types.Arcsin": [
        (
            "cdf(X)(z)\n",
            "Piecewise((0, a > z),\n        (2*asin(sqrt((-a + z)/(-a + b)))/pi, b >= z),\n        (1, True))\n",
            "Piecewise((0, z < a), (2*asin(sqrt((-a + z)/(-a + b)))/pi, z <= b), (1, True))\n",
        ),
    ],
    "sympy.stats.crv_types.Dagum": [
        (
            "cdf(X)(z)\n",
            "Piecewise(((1 + (z/b)**(-a))**(-p), z >= 0), (0, True))\n",
            "Piecewise(((1 + (z/b)**(-a))**(-p), 0 <= z), (0, True))\n",
        ),
    ],
    "sympy.stats.crv_types.Exponential": [
        (
            "cdf(X)(z)\n",
            "Piecewise((1 - exp(-lambda*z), z >= 0), (0, True))\n",
            "Piecewise((1 - exp(-lambda*z), 0 <= z), (0, True))\n",
        ),
    ],
    "sympy.stats.crv_types.GammaInverse": [
        (
            "cdf(X)(z)\n",
            "Piecewise((uppergamma(a, b/z)/gamma(a), z > 0), (0, True))\n",
            "Piecewise((uppergamma(a, b/z)/gamma(a), 0 < z), (0, True))\n",
        ),
    ],
    "sympy.stats.crv_types.Laplace": [
        (
            "cdf(X)(z)\n",
            "Piecewise((exp((-mu + z)/b)/2, mu > z), (1 - exp((mu - z)/b)/2, True))\n",
            "Piecewise((exp((-mu + z)/b)/2, z < mu), (1 - exp((mu - z)/b)/2, True))\n",
        ),
    ],
    "sympy.stats.crv_types.Lomax": [
        (
            "cdf(X)(x)\n",
            "Piecewise((1 - 1/(1 + x/l)**a, x >= 0), (0, True))\n",
            "Piecewise((1 - 1/(1 + x/l)**a, 0 <= x), (0, True))\n",
        ),
    ],
    "sympy.stats.crv_types.Nakagami": [
        (
            "cdf(X)(z)\n",
            "Piecewise((lowergamma(mu, mu*z**2/omega)/gamma(mu), z > 0),\n        (0, True))\n",
            "Piecewise((lowergamma(mu, mu*z**2/omega)/gamma(mu), 0 < z), (0, True))\n",
        ),
    ],
    "sympy.stats.crv_types.Uniform": [
        (
            "density(X)(z)\n",
            "Piecewise((1/(-a + b), (b >= z) & (a <= z)), (0, True))\n",
            "Piecewise((1/(-a + b), a <= z <= b), (0, True))\n",
        ),
        (
            "cdf(X)(z)\n",
            "Piecewise((0, a > z), ((-a + z)/(-a + b), b >= z), (1, True))\n",
            "Piecewise((0, z < a), ((-a + z)/(-a + b), z <= b), (1, True))\n",
        ),
    ],
    "sympy.stats.crv_types.UniformSum": [
        (
            "cdf(X)(z)\n",
            "Piecewise((0, z < 0), (Sum((-1)**_k*(-_k + z)**n*binomial(n, _k),\n                (_k, 0, floor(z)))/factorial(n), n >= z), (1, True))\n",
            "Piecewise((0, z < 0), (Sum((-1)**_k*(-_k + z)**n*binomial(n, _k), (_k, 0, floor(z)))/factorial(n), z <= n), (1, True))\n",
        ),
    ],
    "sympy.stats.rv.where": [
        (
            "where(X**2<1)\n",
            "Domain: (-1 < x) & (x < 1)\n",
            "Domain: -1 < x < 1\n",
        ),
    ],
    "sympy.stats.symbolic_probability.Probability": [
        (
            "prob\n",
            "Probability(X > 1)\n",
            "Probability(1 < X)\n",
        ),
    ],
}
