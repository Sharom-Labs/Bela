"""Reviewed master expectations while the compatibility target remains 1.14.

These edits change literal expectations, never skip tests or catch failures.
Every old literal must have its declared count; source drift fails loudly.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import ast
import doctest
from textwrap import dedent

from just.reference.inequality_display import DOCTEST_EDITS as INEQUALITY_DISPLAY_EDITS
from just.reference.public_citations import public_help

ASECH_PR = "SymPy PR 30454"
ASECH_OLD = "-1/(x*sqrt(1 - x**2))"
ASECH_NEW = "-sqrt(1/(x + 1))/(x*sqrt(1 - x))"
ASECH_HOME = "sympy.functions.elementary.hyperbolic.asech"
CHEBYSHEVT_HOME = "sympy.functions.special.polynomials.chebyshevt"
# chebyshev-t-reflects-noninteger-orders-as-polynomials.md: integer parity
# cannot be applied before specializing an unrestricted order.
CHEBYSHEVT_EDITS = [
    ("chebyshevt(n, -x)\n", "(-1)**n*chebyshevt(n, x)\n", "chebyshevt(n, -x)\n"),
    ("chebyshevt(n, -1)\n", "(-1)**n\n", "chebyshevt(n, -1)\n"),
]
LI_HOME = "sympy.functions.special.error_functions.li"
LI_OLD = "-log(1/log(z))/2 + log(log(z))/2 + Chi(log(z)) - Shi(log(z))"
LI_NEW = "-log(1/log(z))/2 - log(log(z))/2 + Chi(log(z)) + Shi(log(z))"
KRONECKER_HOME = "sympy.matrices.expressions.kronecker.combine_kronecker"
KRONECKER_OLD = "KroneckerProduct(A + B.T, B + A.T)"
KRONECKER_NEW = "KroneckerProduct(A, B) + KroneckerProduct(B.T, A.T)"
PUISEUX_HOME = "sympy.polys.puiseux.PuiseuxRing"
PUISEUX_ROOT_OLD = "2*x**(1/3) + 1/12*x**(4/3) + 23/288*x**(7/3) + -139/20736*x**(10/3)"
PUISEUX_ROOT_NEW = PUISEUX_ROOT_OLD + " + -689/248832*x**(13/3)"
EXCENTERS_HOME = "sympy.geometry.polygon.Triangle.excenters"
EXCENTERS_OLD = "Point2D(12*sqrt(10), 2/3 + sqrt(10)/3)"
# Each center is listed at the side its circle touches
# (triangle-circles-have-wrong-signs-and-sides.md).
EXCENTERS_NEW = "Point2D(2 + sqrt(10), -sqrt(10) - 2)"
PCGS_HOME = "sympy.combinatorics.pc_groups.Collector.induced_pcgs"
PCGS_SOURCE = "[gen.order() for gen in ipcgs]\n"
PCGS_DOC_OLD = "[3]\n"
PCGS_DOC_NEW = "[3, 3]\n"
ODE_HOME = "sympy.solvers.ode.ode.classify_ode"
WIGNER9J_HOME = "sympy.physics.wigner.wigner_9j"
# #27974: independently certified nearest rounding of 1/18 at 216 bits.
# Pinned master's first numeric WANT is itself stale; retain the original call.
WIGNER9J_OLD = "0.05555555555555555555555555555555555555555555555555555555555555555"
WIGNER9J_NEW = "0.05555555555555555555555555555555555555555555555555555555555555556"
CNF_HOME = "sympy.assumptions.cnf.CNF"
CNF_OLD = (
    "{frozenset({Literal(Q.zero(x), True)}),\n"
    "frozenset({Literal(Q.negative(x), False),\n"
    "Literal(Q.positive(x), False), Literal(Q.zero(x), False)})}"
)
CNF_NEW = (
    "{frozenset({Literal(Q.real(x), False)}), frozenset({Literal(Q.zero(x), True)})}"
)
RICCATI_HOME = "sympy.solvers.ode.single.RationalRiccati"
RICCATI_OLD = "Eq(f(x), (4*C1 - 5*x**9 - 4)/(x**2*(C1 + x**9 - 1)))"
RICCATI_NEW = "Eq(f(x), (4*C1 - 5*x**9)/(x**2*(C1 + x**9)))"
ODE_OLD = "('factorable', 'nth_linear_constant_coeff_undetermined_coefficients',\n'nth_linear_constant_coeff_variation_of_parameters',\n'nth_linear_constant_coeff_variation_of_parameters_Integral')"
ODE_NEW = "('nth_linear_constant_coeff_undetermined_coefficients',\n'nth_linear_constant_coeff_variation_of_parameters',\n'nth_linear_constant_coeff_variation_of_parameters_Integral')"
# #30371 (known-differences.md, "Adopted master corrections: full real
# images"): the full real image is S.Reals itself, printed as master's WANT.
FUNCTION_RANGE_HOME = "sympy.calculus.util.function_range"
FUNCTION_RANGE_SOURCES = (
    "function_range(tan(x), x, Interval(-pi/2, pi/2))\n",
    "function_range(log(x), x, S.Reals)\n",
)
FUNCTION_RANGE_OLD = "Interval(-oo, oo)\n"
FUNCTION_RANGE_NEW = "Reals\n"
# Master's exclusive application bound (known-differences.md, "Adopted master
# corrections: identity groups and permutation application bounds").
PERMUTATION_HOME = "sympy.combinatorics.permutations.Permutation"
PERMUTATION_SOURCE = "Permutation(1, 2)(3)\n"
PERMUTATION_OLD = (
    "Traceback (most recent call last):\n...\nIndexError: list index out of range\n"
)
PERMUTATION_NEW = (
    "Traceback (most recent call last):\n...\n"
    "TypeError: 3 should be an integer between 0 and 2\n"
)

# Exact expectations reviewed against their upstream PRs at pinned master
# 33ba4758, not title-based drift leads (asech fix: d9c4af96d4ce).
QUAT_EXP_HOME = "sympy.algebras.quaternion.Quaternion.exp"
QUAT_EXP_OLD = (
    "E*cos(sqrt(29))\n"
    "+ 2*sqrt(29)*E*sin(sqrt(29))/29*i\n"
    "+ 3*sqrt(29)*E*sin(sqrt(29))/29*j\n"
    "+ 4*sqrt(29)*E*sin(sqrt(29))/29*k"
)
QUAT_EXP_NEW = (
    "E*cos(sqrt(29))\n"
    "+ 2*E*sinc(sqrt(29))*i\n"
    "+ 3*E*sinc(sqrt(29))*j\n"
    "+ 4*E*sinc(sqrt(29))*k"
)

# Reviewed error-to-result corrections add an assertion in place of raises().
ADDED_ASSERTIONS = {
    ("polys/tests/test_constructor.py", "test_rootof_primitive_element"): 2,
    (
        "polys/tests/test_polytools.py",
        "test_Poly_rootof_extension_primitive_element",
    ): 2,
    ("integrals/tests/test_integrals.py", "test_issue_3532"): 10,
    ("solvers/tests/test_solveset.py", "test_solve_polynomial"): 3,
    ("concrete/tests/test_products.py", "test_infinite_product"): 1,
    ("concrete/tests/test_sums_products.py", "test_harmonic_sums"): 1,
    ("series/tests/test_limits.py", "test_basic1"): 2,
    ("series/tests/test_limits.py", "test_issue_18521"): 1,
    ("series/tests/test_series.py", "test_exp"): 2,
    ("functions/special/tests/test_spec_polynomials.py", "test_chebyshev"): 2,
    ("concrete/tests/test_products.py", "test_product_pow"): 1,
    ("simplify/tests/test_simplify.py", "test_nsimplify"): 3,
    ("calculus/tests/test_util.py", "test_function_range"): 1,
    ("solvers/tests/test_solveset.py", "test_linear_eq_to_matrix"): 1,
    ("sets/tests/test_sets.py", "test_Eq"): 2,
    ("sets/tests/test_sets.py", "test_is_subset"): 1,
    ("sets/tests/test_sets.py", "test_contains"): 1,
}

# nsimplify-chops-components-beyond-tolerance.md: pinned 1.14 returns
# 0/1 or raises for these inputs; the dialect must preserve the component.
NSIMPLIFY_TIGHT_CASES = ((40, False, "0"), (40, True, "1"), (100, True, None))

TEST_EDITS = {
    # evalf-chop-drops-numbers-inside-the-expression.md: the logarithm of a
    # positive number near 1e-88 is finite; without chop SymPy gives this, too.
    "core/tests/test_evalf.py": {
        "test_evalf_bugs": [
            (
                ").evalf(15, chop=True)) == '-oo'",
                ").evalf(15, chop=True)) == '-202.732554054082'",
            ),
        ],
    },
    # formal-power-series-contradict-their-function.md: x**(n - 2)*sin(x) has
    # the term -x**(n + 1)/6, which SymPy adds to the power two above.
    "series/tests/test_formal.py": {
        "test_fps_symbolic": [
            (
                "(x**(n - 1) + x**(n + 1) + x**(n + 2)/2 + x**n +\n"
                "         x**(n + 4)/24 + x**(n + 5)/60 + O(x**(n + 6), x))",
                "(x**(n - 1) + 5*x**(n + 1)/6 + x**(n + 2)/2 + x**n +\n"
                "         7*x**(n + 3)/40 + x**(n + 4)/24 + 41*x**(n + 5)/5040 +"
                " O(x**(n + 6), x))",
            ),
        ],
    },
    # rsolve-initial-expression-leaks-the-index.md: at n=2 the recurrence
    # requires y(2)=12, not 120. Keep the original input and check the exact
    # solution for all n, without prescribing its expression tree.
    "solvers/tests/test_recurr.py": {
        "test_rsolve": [
            (
                "sol = 2**(2*n)*n*(2*n - 1)**2*(2*n + 1)/12",
                "sol = 4**(n - 1)*(2*n - 1)",
            ),
            (
                "assert factor(expand(yn, func=True)) == sol",
                "assert expand(yn - sol, func=True).simplify() == 0",
            ),
        ],
    },
    "functions/elementary/tests/test_piecewise.py": {
        # periodic-inequalities-are-cut-to-one-period.md: sin(x) >= 0 holds on
        # infinitely many intervals, so there is no finite list of pieces.
        "test__intervals": [
            (
                ")._intervals(x) == (True,\n        [(0, pi, -cos(x), 0), (-oo, oo, cos(x), 1)])",
                ")._intervals(x)[0] is False",
            ),
        ],
    },
    # docs/known-differences.md: Ordering relations in plain-text display.
    "core/tests/test_relational.py": {
        "test_evaluate": [("== 'x >= x'", "== 'x <= x'"), ("== 'x > x'", "== 'x < x'")],
    },
    "stats/tests/test_discrete_rv.py": {
        "test_product_spaces": [("n >= -1), (0, True)", "-1 <= n), (0, True)")],
    },
    "matrices/tests/test_matrices.py": {
        "test_case_6913": [
            ("assert str(a) == 'm[0, 0] > 0'", "assert str(a) == '0 < m[0, 0]'")
        ],
    },
    "matrices/tests/test_matrixbase.py": {
        "test_case_6913": [
            ("assert str(a) == 'm[0, 0] > 0'", "assert str(a) == '0 < m[0, 0]'")
        ],
    },
    # product-fractional-power-loses-phase.md: retain the original
    # constant-base power check and certify the varying-base case too.
    "concrete/tests/test_products.py": {
        # symbolic-infinite-products-and-sums-lose-their-domains.md
        "test_infinite_product": [
            (
                "assert isinstance(Product(2**(1/factorial(n)), (n, 0, oo)), Product)",
                "assert (isinstance(Product(2**(1/factorial(n)), (n, 0, oo)), Product))\n"
                "    rate = Symbol('audit19_rate')\n"
                "    guarded = product(rate, (n, 1, oo))\n"
                "    assert [guarded.subs(rate, t) for t in (Rational(-1, 2), 1, 2, -1)] == [0, 1, oo, Product(-1, (n, 1, oo))]",
            ),
        ],
        "test_product_pow": [
            (
                "assert product(2**f(k), (k, 1, n)) == 2**Sum(f(k), (k, 1, n))",
                (
                    "assert (product(2**f(k), (k, 1, n)) == 2**Sum(f(k), (k, 1, n)))\n"
                    "    j, upper = symbols('j upper', positive=True, integer=True)\n"
                    "    phase = product((-j - 1)**Rational(3, 2), (j, 1, upper))\n"
                    "    assert phase.subs(upper, 2).doit() == -6*sqrt(6)"
                ),
            ),
        ],
    },
    "simplify/tests/test_simplify.py": {
        "test_nsimplify": [
            (
                "assert nsimplify(1e-42, rational=True) != 0",
                "assert 0 != nsimplify(1e-42, rational=True)"
                + "".join(
                    f"\n    tight = {'1 + I*' if imaginary else ''}Float('1e-{digits}', 70)"
                    f"\n    assert nsimplify(tight, rational=False, tolerance=1e-{digits + 5}) == tight"
                    for digits, imaginary, _ in NSIMPLIFY_TIGHT_CASES
                ),
            ),
        ],
    },
    # docs/known-differences/beta-density-and-cdf-escape-the-support.md
    "stats/tests/test_continuous_rv.py": {
        # docs/known-differences.md: Ordered bounds display.
        "test_triangular": [
            ("(a <= x) & (c > x)", "a <= x < c"),
            ("(b >= x) & (c < x)", "c < x <= b"),
        ],
        "test_beta": [
            (
                "== x**(a - 1)*(1 - x)**(b - 1)/beta(a, b)",
                "== Piecewise((0, x < 0), (x**(a - 1)*(1 - x)**(b - 1)/beta(a, b), x <= 1), (0, True))",
            ),
        ],
        # rayleigh-and-reciprocal-cdfs-escape-the-support.md
        "test_rayleigh": [
            (
                "assert cdf(X)(x) == 1 - exp(-x**2/(2*sigma**2))",
                "assert cdf(X)(x) == Piecewise((0, x <= 0), (1 - exp(-x**2/(2*sigma**2)), True))",
            ),
            (
                "assert diff(cdf(X)(x), x) == density(X)(x)",
                "xp = Symbol('positive_cdf_x', positive=True)\n"
                "    assert diff(cdf(X)(xp), xp) == density(X)(xp)",
            ),
        ],
        "test_reciprocal": [
            (
                "assert cdf(X)(x) == Piecewise((log(a)/(log(a) - log(b)) - log(x)/(log(a) - log(b)), a <= x), (0, True))",
                "assert cdf(X)(x) == Piecewise((0, x <= a), (log(a)/(log(a) - log(b)) - log(x)/(log(a) - log(b)), x < b), (1, True))",
            ),
        ],
    },
    # Verified SymPy bug bela fixes (docs/known-differences-index.md, "sec substitution
    # restriction"): x = c*sec(theta) with sqrt(sec**2 - 1) -> tan holds for
    # x > c, not SymPy's copied sine-case -c < x < c.
    "integrals/tests/test_meijerint.py": {
        # Verified SymPy bug bela fixes (docs/known-differences-index.md, bug 8): the
        # Meijer-G result is wrong inside its own region (or for some
        # parameter values) with no piece to keep; bela declines it.
        "test_indefinite_1_bug": [
            (
                "== -b*(1 + t/b)**(1 - a)/(a*b**a - b**a)",
                "== Integral((b + t)**(-a), t)",
            )
        ],
        # SymPy's value is odd in h, the integral even; the binomial repair
        # (bug 9) gives the inner antiderivative for every h.
        "test_issue_10211": [
            (
                "== \\\n        2*sqrt(1 + w**2/h**2)/h - 2/h",
                "== \\\n        2*sqrt(h**2 + w**2)/h**2 - 2*sqrt(h**2)/h**2",
            )
        ],
        # The hyper result is odd in R and the integrand even: wrong for
        # every R < 0 (R = -2, r = 1/2: relative error 0.97), seen once
        # polar factors get their values at probes; bela declines it.
        "test_issue_10681": [
            (
                "assert RR.almosteq((f/g).n(), 1.0, 1e-12)",
                "assert f.has(Integral)",
            )
        ],
        "test_pr_23583": [
            (
                "== \\\n           Piecewise((acosh(x - I), Abs((x - I)**2) > 1), (-I*asin(x - I), True))",
                "== Integral(1/sqrt((x - I)**2-1), x)",
            )
        ],
        # Verified SymPy bug bela fixes (docs/known-differences-index.md, bug 9): the
        # Meijer-G result treats x as polar; bela rebuilds it by the
        # substitution u = x**2 (right everywhere).
        "test_messy": [
            (
                "assert integrate(1/x/sqrt(1 - x**2), x, meijerg=True) == \\\n        Piecewise((-acosh(1/x), abs(x**(-2)) > 1), (I*asin(1/x), True))",
                "assert integrate(1/x/sqrt(1 - x**2), x, meijerg=True) == \\\n        -acosh(1/sqrt(x**2))",
            )
        ],
        # Verified SymPy bug bela fixes (docs/known-differences-index.md, bug 9):
        # `lowergamma(2/3, x**6)` takes `(x**6)**(1/3)` as `x**2`, wrong for
        # non-real x; bela keeps the polar factor apart.
        "test_branch_bug": [
            (
                "        - 2*gamma(Rational(2, 3))*lowergamma(Rational(2, 3), x**6)/(3*sqrt(pi)*gamma(Rational(5, 3)))",
                "        - 2*x**4*gamma(Rational(2, 3))*lowergamma(Rational(2, 3), x**6)/(3*sqrt(pi)*(x**6)**Rational(2, 3)*gamma(Rational(5, 3)))",
            )
        ],
    },
    "integrals/tests/test_manual.py": {
        "test_manualintegrate_trig_substitution": [
            (
                """And(x < Rational(3, 4), x > Rational(-3, 4))))""",
                """x > Rational(3, 4)))""",
            )
        ],
    },
    # #20898: constant jumps belong to real definite integration, not indefinite forms.
    "integrals/tests/test_integrals.py": {
        # definite-integrals-use-primitive-conditions-at-parametric-endpoints.md:
        # the pole at x = -y, or at im(a) = +-1, can lie on the path.
        "test_issue_14096": [
            (
                "assert integrate(1/(x + y)**2, (x, 0, 1)) == -1/(y + 1) + 1/y",
                "assert integrate(1/(x + y)**2, (x, 0, 1)) == Piecewise("
                "(-1/(y + 1) + 1/y, (re(y) > 0) | (re(y) < -1) | Ne(im(y), 0)), "
                "(Integral((x + y)**(-2), (x, 0, 1)), True))",
            ),
        ],
        "test_issue_21721": [
            (
                "assert integrate(1/(pi*(1+(x-a)**2)),(x,-oo,oo)).expand() == \\\n"
                "    -Heaviside(im(a) - 1, 0) + Heaviside(im(a) + 1, 0)",
                "assert integrate(1/(pi*(1+(x-a)**2)),(x,-oo,oo)).expand().args[0].args == (\n"
                "        -Heaviside(im(a) - 1, 0) + Heaviside(im(a) + 1, 0), Ne(im(a), -1) & Ne(im(a), 1))",
            ),
        ],
        # definite-integrals-use-primitive-conditions-at-parametric-endpoints.md
        "test_issue_3532": [
            (
                "assert integrate(exp(-x), (x, 0, oo)) == 1",
                "assert 1 == integrate(exp(-x), (x, 0, oo))\n"
                "    coeff = Symbol('audit18_coeff')\n"
                "    laplace = integrate(exp(-(coeff + 1)*x), (x, 0, oo))\n"
                "    assert (laplace.subs(coeff, 1 + I) - (2-I)/5).expand(complex=True) == 0\n"
                "    assert laplace.subs(coeff, -1) == oo\n"
                "    assert integrate(x**coeff, (x, 0, 1)).subs(coeff, -2) == oo\n"
                "    assert (integrate(exp(coeff*x), (x, 0, 1)).subs(coeff, I) - (exp(I)-1)/I).expand() == 0\n"
                "    scale = Symbol('audit19_scale')\n"
                "    finite_exp = integrate(scale*exp(coeff*x), (x, 0, 2))\n"
                "    assert [finite_exp.subs(coeff, 0).subs(scale, s) for s in (0, I)] == [0, 2*I]\n"
                "    assert integrate(4*exp(-coeff*x), (x, 0, oo)).subs(coeff, 0) == oo\n"
                "    assert integrate(x**coeff, (x, 0, 3)).subs(coeff, -2) == oo\n"
                "    assert (integrate(scale*cos(coeff*x), (x, 0, 2)).subs(coeff, I).subs(scale, 1) - sin(2*I)/I).expand(complex=True).expand() == 0\n"
                "    rational = integrate(scale/(1+coeff*x)**2, (x, 0, 2))\n"
                "    assert [rational.subs(coeff, t).subs(scale, 1) for t in (0, -1, 1)] == [2, oo, S(2)/3]\n"
                "    moment = integrate(scale*x**coeff*log(x), (x, 0, 1))\n"
                "    assert [moment.subs(coeff, t).subs(scale, 1) for t in (-2, -1, 0, 1)] == [-oo, -oo, -1, -S(1)/4]",
            ),
        ],
        # Verified SymPy bugs bela fixes (docs/known-differences-index.md, "Integrals with
        # Piecewise branches that are wrong on half of their stated region"):
        # SymPy's other piece fails diff(F, x) == f inside its own condition.
        "test_issue_4492": [
            (
                """Piecewise(
        (I*(2*x**5 - 15*x**3 + 25*x - 25*sqrt(x**2 - 5)*acosh(sqrt(5)*x/5)) /
            (8*sqrt(x**2 - 5)), (x > sqrt(5)) | (x < -sqrt(5))),
        ((2*x**5 - 15*x**3 + 25*x - 25*sqrt(5 - x**2)*asin(sqrt(5)*x/5)) /
            (-8*sqrt(-x**2 + 5)), True))""",
                """((2*x**5 - 15*x**3 + 25*x - 25*sqrt(5 - x**2)*asin(sqrt(5)*x/5)) /
            (-8*sqrt(-x**2 + 5)))""",
            )
        ],
        "test_issue_4884": [
            (
                """Piecewise(
            (2*sqrt(x)*(x + 1)**2/5 - 2*sqrt(x)*(x + 1)/15 - 4*sqrt(x)/15,
            Abs(x + 1) > 1),
            (2*I*sqrt(-x)*(x + 1)**2/5 - 2*I*sqrt(-x)*(x + 1)/15 -
            4*I*sqrt(-x)/15, True))""",
                """(2*sqrt(x)*(x + 1)**2/5 - 2*sqrt(x)*(x + 1)/15 - 4*sqrt(x)/15)""",
            )
        ],
        # meijer-g-antiderivatives-that-treat-x-as-a-polar-number.md:
        # the pinned primitive has the wrong sign for negative y and
        # loses the defined y=0 fiber of the integrand.
        "test_old_issues": [
            (
                "assert I2 == x/(y**3*sqrt(x**2/y**2 + 1))",
                "assert I2 == Piecewise(\n"
                "        (x/(y**2*sqrt(x**2 + y**2)), Ne(y**2, 0)),\n"
                "        (-x/(2*(x**2)**Rational(3, 2)), True))",
            )
        ],
        # heurisch_wrapper leaves out the a = b = 0 case, where the
        # integrand is undefined (SymPy's own XXX comment there).
        "test_issue_23718": [
            (
                "        (zoo*(-log(tan(x/2) - 1) + log(tan(x/2) + 1)),  Eq(a, 0) & Eq(b, 0)),\n",
                "",
            )
        ],
        # definite-integrals-fail-at-complex-parameters.md
        "test_issue_15509": [
            ("(a > -oo) & (a < oo) & Ne(a, 0)", "Ne(a, 0)"),
        ],
        "test_issue_7827": [
            ("(n > -oo) & (n < oo) & Ne(n, 0)", "Ne(n, 0)"),
        ],
        "test_issue_5547": [
            ("(R0 > -oo) & (R0 < oo) & Ne(R0, 0)", "Ne(R0, 0)"),
        ],
        "test_issue_2975": [
            (
                "== w/(C**(S(3)/2)*sqrt(1 + w**2/(4*C)))",
                "== w/(C*sqrt(C + w**2/4))",
            )
        ],
        "test_pr_23583": [
            (
                "== Piecewise((acosh(x - I), Abs((x - I)**2) > 1), (-I*asin(x - I), True))",
                "== log(2*x + 2*sqrt(x**2 - 2*I*x - 2) - 2*I)",
            )
        ],
        "test_issue_8623": [
            (
                "assert integrate((1 + cos(2*x))/(3 - 2*cos(2*x))) == -x/2 + sqrt(5)*(atan(sqrt(5)*tan(x)) + \\\n        pi*floor((x - pi/2)/pi))/2",
                "assert integrate((1 + cos(2*x))/(3 - 2*cos(2*x))) == -x/2 + sqrt(5)*atan(sqrt(5)*tan(x))/2",
            )
        ],
        "test_issue_9569": [
            (
                "assert integrate(1/(2 - cos(x))) == 2*sqrt(3)*(atan(sqrt(3)*tan(x/2)) + pi*floor((x/2 - pi/2)/pi))/3",
                "assert integrate(1/(2 - cos(x))) == 2*sqrt(3)*atan(sqrt(3)*tan(x/2))/3",
            )
        ],
        "test_issue_13749": [
            (
                "assert integrate(1/(2 + cos(x))) == 2*sqrt(3)*(atan(sqrt(3)*tan(x/2)/3) + pi*floor((x/2 - pi/2)/pi))/3",
                "assert integrate(1/(2 + cos(x))) == 2*sqrt(3)*atan(sqrt(3)*tan(x/2)/3)/3",
            )
        ],
    },
    # Unicode lexer: parentheses imply multiplication, not a Python call.
    # Only this expected dictionary value changes; the Mathematica input stays.
    "parsing/tests/test_mathematica.py": {
        "test_mathematica": [
            ("'Cos(1/2 * π)': 'Cos(π/2)'", "'Cos(1/2 * π)': 'Cos*π/2'")
        ],
        # Held unary Plus and postfix application direction: exact master
        # WANTs, independently checked by raw trees and native value controls.
        "test_parser_mathematica_tokenizer": [
            ('chain("+x") == "x"', 'chain("+x") == ["Plus", "x"]'),
            (
                'chain("+Sin[x]") == ["Sin", "x"]',
                'chain("+Sin[x]") == ["Plus", ["Sin", "x"]]',
            ),
            ('chain("(+x)") == "x"', 'chain("(+x)") == ["Plus", "x"]'),
            ('chain("a//b") == ["a", "b"]', 'chain("a//b") == ["b", "a"]'),
            (
                'chain("a//b//c") == [["a", "b"], "c"]',
                'chain("a//b//c") == ["c", ["b", "a"]]',
            ),
            (
                'chain("a//b//c//d") == [[["a", "b"], "c"], "d"]',
                'chain("a//b//c//d") == ["d", ["c", ["b", "a"]]]',
            ),
            ('chain("#n") == ["Slot", "n"]', 'chain("#n") == ["Slot", ["_Str", "n"]]'),
            (
                'chain("##a") == ["SlotSequence", "a"]',
                'chain("##a") == ["Times", ["SlotSequence", "1"], "a"]',
            ),
        ],
    },
    # Existing Boolean opt-out adoption: keep the requested XOR order. This
    # original guard had not yet been reconciled with the reviewed policy.
    "printing/tests/test_str.py": {
        "test_Xor": [('== "x ^ y"', '== "y ^ x"')],
        # docs/known-differences.md: Ordering relations in plain-text display.
        "test_RandomDomain": [
            ('"Domain: (0 < x1) & (x1 < oo)"', '"Domain: 0 < x1 < oo"'),
        ],
        "test_printing_stats": [
            ('"Probability(x > 0)*I"', '"Probability(0 < x)*I"'),
        ],
    },
    # #28736: only padding of the superscript row changes; same inputs and assertions.
    "physics/vector/tests/test_printing.py": {
        "test_dyadic_pretty_print": [
            (
                '"""\\\n 2\na  n_x|n_y + b n_y|n_y + c*sin(alpha) n_z|n_y\\\n"""',
                '"""\\\n 2                                           \\n\\\na  n_x|n_y + b n_y|n_y + c*sin(alpha) n_z|n_y\\\n"""',
            ),
            (
                '"""\\\n 2\na  n_x⊗n_y + b n_y⊗n_y + c⋅sin(α) n_z⊗n_y\\\n"""',
                '"""\\\n 2                                       \\n\\\na  n_x⊗n_y + b n_y⊗n_y + c⋅sin(α) n_z⊗n_y\\\n"""',
            ),
        ],
    },
    "calculus/tests/test_util.py": {
        "test_function_range": [
            (
                (
                    "raises(NotImplementedError, lambda : function_range(\n"
                    "        sin(x) + x, x, S.Reals)) # issue 13273"
                ),
                "assert function_range(sin(x) + x, x, S.Reals) == S.Reals  # #30371",
            ),
        ],
    },
    # PR #30428: retain the C++ input and all assertions; only grouping changes.
    # Boolean evaluate=False now preserves XOR argument order. All 44
    # original transform/printer inputs are identical in 1.14 and master;
    # only these 15 literal expected strings differ (704 compiled truth rows).
    "printing/tests/test_fortran.py": {
        "test_fcode_Xlogical": [
            ('"y .neqv. .not. x"', '".not. x .neqv. y"'),
            ('"y .eqv. (x .neqv. z)"', '"y .eqv. (z .neqv. x)"'),
            ('"x .neqv. (y .eqv. z)"', '"(y .eqv. z) .neqv. x"'),
            ('"y .neqv. (x .eqv. z)"', '"(x .eqv. z) .neqv. y"'),
            ('"z .neqv. (x .eqv. y)"', '"(x .eqv. y) .neqv. z"'),
            ('"x .neqv. y .and. z"', '"y .and. z .neqv. x"'),
            ('"y .neqv. x .and. z"', '"x .and. z .neqv. y"'),
            ('"z .neqv. x .and. y"', '"x .and. y .neqv. z"'),
            ('"y .and. (x .neqv. z)"', '"y .and. (z .neqv. x)"'),
            ('"x .neqv. y .or. z"', '"y .or. z .neqv. x"'),
            ('"y .neqv. x .or. z"', '"x .or. z .neqv. y"'),
            ('"z .neqv. x .or. y"', '"x .or. y .neqv. z"'),
            ('"y .or. (x .neqv. z)"', '"y .or. (z .neqv. x)"'),
            ('"x .neqv. z .neqv. .not. y"', '"x .neqv. .not. y .neqv. z"'),
            ('"y .neqv. z .neqv. .not. x"', '".not. x .neqv. y .neqv. z"'),
        ],
    },
    "printing/tests/test_cxx.py": {
        "test_CXX17CodePrinter": [
            ("std::pow(M_PI, -1.0/2.0*x)", "std::pow(M_PI, -(1.0/2.0)*x)"),
        ],
    },
    # PR #30428, consequential form: the curve's Gaussian exponent
    # -(l_M_tilde - c1)**2/(2*(c2 + c3*l_M_tilde)**2) prints its negative
    # rational factor grouped, as master's own test expects. Every printer
    # input and assertion is retained.
    "physics/biomechanics/tests/test_curve.py": {
        "TestFiberForceLengthActiveDeGroote2016::test_print_code": [
            ("exp(-1.0/2.0*", "exp(-(1.0/2.0)*", 12),
            ("exp(-1/2*", "exp(-(1/2)*", 12),
            (
                "exp(-mpmath.mpf(1)/mpmath.mpf(2)*",
                "exp(-(mpmath.mpf(1)/mpmath.mpf(2))*",
                2,
            ),
        ],
        "TestFiberForceLengthActiveDeGroote2016::test_derivative_print_code": [
            ("math.exp(-1/2*", "math.exp(-(1/2)*", 2),
        ],
    },
    # PR #30512: only the five reviewed sol literals; all ODE inputs retained.
    "solvers/ode/tests/test_single.py": {
        # collect-splits-a-complex-exponential.md: exp(x**3/3) isn't the
        # principal cube root of exp(x**3) for every x.
        "_get_examples_ode_sol_lie_group": [
            ("C1*exp(x**3)**Rational(1, 3)", "C1*exp(x**3/3)")
        ],
        # Verified SymPy bug bela fixes (docs/known-differences-index.md, bug 9): the
        # 1st_homogeneous_coeff_subs_indep_div_dep integral of
        # -1/(u*sqrt(1 - u**2)) is acosh(1/sqrt(u**2)) (SymPy's Piecewise
        # is wrong inside its own regions), whose solution
        # ode_sol_simplicity ranks first (47 against 93), as SymPy would.
        "_get_examples_ode_sol_1st_homogeneous_coeff_best": [
            # checkodesol-confirms-solutions-valid-only-for-positive-symbols.md:
            # the solution holds for f > 0 only, so checkodesol declines it.
            (
                "'eq': (x + sqrt(f(x)**2 - x*f(x)))*f(x).diff(x) - f(x),\n",
                "'eq': (x + sqrt(f(x)**2 - x*f(x)))*f(x).diff(x) - f(x), 'checkodesol_XFAIL': True,\n",
            ),
            (
                "'sol': [Eq(f(x), -C1*sqrt(-x/(x - 2*C1))), Eq(f(x), C1*sqrt(-x/(x - 2*C1)))],",
                "'sol': [Eq(log(f(x)), C1 + acosh(1/sqrt(x**2/f(x)**2)))],",
            ),
            (
                "    return {\n            'hint': \"1st_homogeneous_coeff_best\",",
                # Re-indented so the reviewed literal is replaced, not kept.
                "    from sympy import acosh\n    return {\n        'hint': \"1st_homogeneous_coeff_best\",",
            ),
        ],
        # checkodesol-confirms-solutions-valid-only-for-positive-symbols.md:
        # these three hold on part of the domain only, or (fact_19) the new
        # answer 2*x*sqrt(x**3)/5 is the one valid for every x.
        "_get_examples_ode_sol_separable": [
            (
                "'eq': f(x).diff(x) - f(x)*log(f(x))/tan(x),\n",
                "'eq': f(x).diff(x) - f(x)*log(f(x))/tan(x), 'checkodesol_XFAIL': True,\n",
            ),
        ],
        "_get_examples_ode_sol_1st_exact": [
            (
                "'eq': x*sqrt(x**2 + f(x)**2) - (x**2*f(x)/(f(x) - sqrt(x**2 + f(x)**2)))*f(x).diff(x),\n",
                "'eq': x*sqrt(x**2 + f(x)**2) - (x**2*f(x)/(f(x) - sqrt(x**2 + f(x)**2)))*f(x).diff(x), 'checkodesol_XFAIL': True,\n",
            ),
        ],
        "_get_examples_ode_sol_factorable": [
            (
                "'sol': [Eq(f(x), C1 - 2*x**Rational(5,2)/5), Eq(f(x), C1 + 2*x**Rational(5,2)/5)],",
                "'sol': [Eq(f(x), C1 - 2*x*sqrt(x**3)/5), Eq(f(x), C1 + 2*x*sqrt(x**3)/5)],",
            ),
        ],
        "_get_examples_ode_sol_1st_rational_riccati": [
            (
                "[Eq(f(x), x*(C1 + x**2 + 1)/(C1 + x**2 - 1))]",
                "[Eq(f(x), x*(C1 + x**2 + 2)/(C1 + x**2))]",
            ),
            (
                "[Eq(f(x), x*(C1*x - x + 1)/(C1 + x**2 - 1))]",
                "[Eq(f(x), x*(C1*x + 1)/(C1 + x**2))]",
            ),
            (
                (
                    "[Eq(f(x), (9*C1*x - 6*C1 - 15*x**5 + "
                    "60*x**4 - 94*x**3 + 72*x**2 - \\\n"
                    "            33*x + 8)/(6*C1*x**2 - "
                    "9*C1*x + 3*C1 + 6*x**6 - 29*x**5 + "
                    "57*x**4 - \\\n"
                    "            58*x**3 + 28*x**2 - 3*x "
                    "- 1))]"
                ),
                (
                    "[Eq(f(x), (9*C1*x - 6*C1 - 15*x**5 + "
                    "60*x**4 - 94*x**3 + 72*x**2 - \\\n"
                    "            30*x + 6)/(6*C1*x**2 - "
                    "9*C1*x + 3*C1 + 6*x**6 - 29*x**5 + "
                    "57*x**4 - \\\n"
                    "            58*x**3 + 30*x**2 - "
                    "6*x))]"
                ),
            ),
            (
                (
                    "[Eq(f(x), (-C1 - x**3 + x**2 - 2*x + "
                    "1)/(C1*x - C1 + x**4 - x**3 + x**2 - "
                    "\\\n"
                    "            2*x + 1))]"
                ),
                (
                    "[Eq(f(x), (-C1 - x**3 + x**2 - "
                    "2*x)/(C1*x - C1 + x**4 - x**3 + x**2 "
                    "- x))]"
                ),
            ),
            (
                "[Eq(f(x), (-I*C1 + I*x**4 + I)/(C1 + x**4 - 1))]",
                "[Eq(f(x), (-I*C1 + I*x**4)/(C1 + x**4))]",
            ),
        ],
    },
    # root-sums-need-not-generate-the-splitting-field.md. Both corrected
    # tests are fast in bela, so execute them instead of skipping them.
    "polys/tests/test_constructor.py": {
        "test_rootof_primitive_element": [
            ("@tooslow\n", "\n"),
            (
                "    K12 = QQ.algebraic_field(r1 + r2)\n"
                + "    assert construct_domain([r1, r2], extension=True) == (\n"
                + "            K12, [K12.from_sympy(r1), K12.from_sympy(r2)])",
                "    K12 = QQ.algebraic_field(r1 + 2*r2)\n"
                + "    K, images = construct_domain([r1, r2], extension=True)\n"
                + "    assert (K, images) == (K12, [K12.from_sympy(r1), K12.from_sympy(r2)])\n"
                + "    assert K.ext.minpoly.degree() == 6\n"
                + "    assert all(r**3 + r + K.one == K.zero for r in images)",
            ),
        ],
    },
    "polys/tests/test_polytools.py": {
        "test_Poly_rootof_extension_primitive_element": [
            ("@tooslow\n", "\n"),
            (
                "    K12 = QQ.algebraic_field(r1 + r2)\n"
                + "    assert Poly(r1*y + r2, y, extension=True) == Poly(r1*y + r2, y, domain=K12)",
                "    K12 = QQ.algebraic_field(r1 + 2*r2)\n"
                + "    p = Poly(r1*y + r2, y, extension=True)\n"
                + "    assert p == Poly(r1*y + r2, y, domain=K12)\n"
                + "    assert p.domain.ext.minpoly.degree() == 6\n"
                + "    assert all(r**3 + r + K12(3) == K12.zero for r in map(K12.from_sympy, (r1, r2)))",
            ),
        ],
    },
    # PR #28189: finite branch-safe factor bases; unchanged original calls.
    # Pairwise literal checks keep all four powsimp calls and assertion counts.
    "polys/tests/test_polyroots.py": {
        "test_roots_binomial": [
            (
                "assert powsimp(r0[0]) == powsimp(r1[0])",
                "assert (powsimp(r0[0]), powsimp(r1[0])) == (powsimp(-sqrt(b1)*sqrt(-1/a1)), powsimp(-I*sqrt(b1)/sqrt(a1)))",
            ),
            (
                "assert powsimp(r0[1]) == powsimp(r1[1])",
                "assert (powsimp(r0[1]), powsimp(r1[1])) == (powsimp(sqrt(b1)*sqrt(-1/a1)), powsimp(I*sqrt(b1)/sqrt(a1)))",
            ),
        ],
        "test_issue_22768": [
            (
                """{
        r: 1,
        -r*(1 + sqrt(3)*I)/2: 1,
        r*(-1 + sqrt(3)*I)/2: 1}""",
                """{
        -(a + 1)**(S(5)/3)/a**(S(1)/3): 1,
        (1 - sqrt(3)*I)*(a + 1)**(S(5)/3)/(2*a**(S(1)/3)): 1,
        (1 + sqrt(3)*I)*(a + 1)**(S(5)/3)/(2*a**(S(1)/3)): 1,
    }""",
            ),
        ],
    },
    "functions/special/tests/test_spec_polynomials.py": {
        "test_chebyshev": [
            (
                "assert chebyshevt(n, -x) == (-1)**n*chebyshevt(n, x)",
                "t = chebyshevt(n, -x)\n"
                "    assert t == chebyshevt(n, -x, evaluate=False)\n"
                "    assert t.subs({n: S.Half, x: S.One}).evalf() == 0\n"
                "    k = Symbol('k', integer=True)\n"
                "    assert chebyshevt(k, -x) == (-1)**k*chebyshevt(k, x)",
            )
        ],
        "test_legendre": [
            (
                """{
        sqrt(Rational(3, 7) - Rational(2, 35)*sqrt(30)): 1,
        -sqrt(Rational(3, 7) - Rational(2, 35)*sqrt(30)): 1,
        sqrt(Rational(3, 7) + Rational(2, 35)*sqrt(30)): 1,
        -sqrt(Rational(3, 7) + Rational(2, 35)*sqrt(30)): 1,
    }""",
                """{
        sqrt(35)*sqrt(15 - 2*sqrt(30))/35: 1,
        -sqrt(35)*sqrt(15 - 2*sqrt(30))/35: 1,
        -sqrt(35)*sqrt(2*sqrt(30) + 15)/35: 1,
        sqrt(35)*sqrt(2*sqrt(30) + 15)/35: 1
    }""",
            ),
        ],
    },
    "physics/control/tests/test_lti.py": {
        "test_TransferFunction_functions": [
            (
                """[7**(Rational(2, 3))*(-s)**(Rational(1, 3))/7, -7**(Rational(2, 3))*(-s)**(Rational(1, 3))/14 -
        sqrt(3)*7**(Rational(2, 3))*I*(-s)**(Rational(1, 3))/14, -7**(Rational(2, 3))*(-s)**(Rational(1, 3))/14 + sqrt(3)*7**(Rational(2, 3))*I*(-s)**(Rational(1, 3))/14]""",
                """[
        -7**(S(2)/3)*s**(S(1)/3)/7,
        7**(S(2)/3)*s**(S(1)/3)/14 - sqrt(3)*7**(S(2)/3)*I*s**(S(1)/3)/14,
        7**(S(2)/3)*s**(S(1)/3)/14 + sqrt(3)*7**(S(2)/3)*I*s**(S(1)/3)/14
    ]""",
            ),
            (
                """[(s/a1)**(Rational(1, 3)), -(s/a1)**(Rational(1, 3))/2 - sqrt(3)*I*(s/a1)**(Rational(1, 3))/2,
        -(s/a1)**(Rational(1, 3))/2 + sqrt(3)*I*(s/a1)**(Rational(1, 3))/2]""",
                """[
        s**(S(1)/3)/a1**(S(1)/3),
        -s**(S(1)/3)/(2*a1**(S(1)/3)) - sqrt(3)*I*s**(S(1)/3)/(2*a1**(S(1)/3)),
        -s**(S(1)/3)/(2*a1**(S(1)/3)) + sqrt(3)*I*s**(S(1)/3)/(2*a1**(S(1)/3))
    ]""",
            ),
        ],
    },
    "solvers/ode/tests/test_systems.py": {
        "test_nonlinear_2eq_order1": [
            # Verified SymPy bug bela fixes (docs/known-differences-index.md, bug 8):
            # sol3 comes from integrate(3/(u*sqrt(C1 + 6*u**3)), u) =
            # -2*asinh(sqrt(6)*sqrt(C1)/(6*u**(3/2)))/sqrt(C1), wrong for
            # real u with C1 + 6*u**3 < 0 even for C1 > 0. bela integrates
            # it by u = x**3 to an atan form right everywhere, and solves
            # from that (neither system solution satisfies the ODE at every
            # point; SymPy's own checksysodesol for it is a FIXME).
            (
                """    sol3 = [
        Eq(x(t), 6**tt/(6*(-sinh(sqrt(C1)*(C2 + t)/2)/sqrt(C1))**tt)),
        Eq(y(t), sqrt(C1 + C1/sinh(sqrt(C1)*(C2 + t)/2)**2)/3)]""",
                """    from sympy import Ne, Piecewise, nan
    sol3 = [
        Eq(x(t), Piecewise((-S(6)**(S(2)/3)*C1**(S(1)/3)*(cos(sqrt(-C1)*(C2 + t)/S(2))**(S(-2)))**(S(1)/3)/S(6), Ne(C1, S(0))), (nan, True))),
        Eq(y(t), sqrt(C1 + S(6)*Piecewise((-C1/(S(6)*cos(sqrt(-C1)*(C2 + t)/S(2))**S(2)), Ne(C1, S(0))), (nan, True)))/S(3)),
        Eq(x(t), Piecewise((C1**(S(1)/3)*(S(6)**(S(2)/3) - S(3)*S(2)**(S(2)/3)*S(3)**(S(1)/6)*I)*(cos(sqrt(-C1)*(C2 + t)/S(2))**(S(-2)))**(S(1)/3)/S(12), Ne(C1, S(0))), (nan, True))),
        Eq(y(t), sqrt(C1 + S(6)*Piecewise((C1*(S(6)**(S(2)/3) - S(3)*S(2)**(S(2)/3)*S(3)**(S(1)/6)*I)**S(3)/(S(1728)*cos(sqrt(-C1)*(C2 + t)/S(2))**S(2)), Ne(C1, S(0))), (nan, True)))/S(3)),
        Eq(x(t), Piecewise((C1**(S(1)/3)*(S(6)**(S(2)/3) + S(3)*S(2)**(S(2)/3)*S(3)**(S(1)/6)*I)*(cos(sqrt(-C1)*(C2 + t)/S(2))**(S(-2)))**(S(1)/3)/S(12), Ne(C1, S(0))), (nan, True))),
        Eq(y(t), sqrt(C1 + S(6)*Piecewise((C1*(S(6)**(S(2)/3) + S(3)*S(2)**(S(2)/3)*S(3)**(S(1)/6)*I)**S(3)/(S(1728)*cos(sqrt(-C1)*(C2 + t)/S(2))**S(2)), Ne(C1, S(0))), (nan, True)))/S(3)),
        Eq(x(t), Piecewise((S(6)**(S(2)/3)*(C1 - S(4)/(C2 + t)**S(2))**(S(1)/3)/S(12) - S(2)**(S(2)/3)*S(3)**(S(1)/6)*I*(C1 - S(4)/(C2 + t)**S(2))**(S(1)/3)/S(4), Eq(C1, S(0))), (nan, True))),
        Eq(y(t), sqrt(C1 + S(6)*Piecewise(((S(6)**(S(2)/3)*(C1 - S(4)/(C2 + t)**S(2))**(S(1)/3)/S(12) - S(2)**(S(2)/3)*S(3)**(S(1)/6)*I*(C1 - S(4)/(C2 + t)**S(2))**(S(1)/3)/S(4))**S(3), Eq(C1, S(0))), (nan, True)))/S(3)),
        Eq(x(t), Piecewise((S(6)**(S(2)/3)*(C1 - S(4)/(C2 + t)**S(2))**(S(1)/3)/S(12) + S(2)**(S(2)/3)*S(3)**(S(1)/6)*I*(C1 - S(4)/(C2 + t)**S(2))**(S(1)/3)/S(4), Eq(C1, S(0))), (nan, True))),
        Eq(y(t), sqrt(C1 + S(6)*Piecewise(((S(6)**(S(2)/3)*(C1 - S(4)/(C2 + t)**S(2))**(S(1)/3)/S(12) + S(2)**(S(2)/3)*S(3)**(S(1)/6)*I*(C1 - S(4)/(C2 + t)**S(2))**(S(1)/3)/S(4))**S(3), Eq(C1, S(0))), (nan, True)))/S(3))]""",
            ),
            (
                """[
        Eq(x(t), C1*exp((-1/(4*C2 + 4*t))**(Rational(-1, 4)))),
        Eq(y(t), -(-1/(4*C2 + 4*t))**Rational(1, 4)),
        Eq(x(t), C1*exp(-1/(-1/(4*C2 + 4*t))**Rational(1, 4))),
        Eq(y(t), (-1/(4*C2 + 4*t))**Rational(1, 4)),
        Eq(x(t), C1*exp(-I/(-1/(4*C2 + 4*t))**Rational(1, 4))),
        Eq(y(t), -I*(-1/(4*C2 + 4*t))**Rational(1, 4)),
        Eq(x(t), C1*exp(I/(-1/(4*C2 + 4*t))**Rational(1, 4))),
        Eq(y(t), I*(-1/(4*C2 + 4*t))**Rational(1, 4))]""",
                """[
        Eq(x(t), C1*exp(-1/(-1/(2*(C2 + t)**(S(1)/4)) - I/(2*(C2 + t)**(S(1)/4))))),
        Eq(y(t), -1/(2*(C2 + t)**(S(1)/4)) - I/(2*(C2 + t)**(S(1)/4))),
        Eq(x(t), C1*exp(-1/(-1/(2*(C2 + t)**(S(1)/4)) + I/(2*(C2 + t)**(S(1)/4))))),
        Eq(y(t), -1/(2*(C2 + t)**(S(1)/4)) + I/(2*(C2 + t)**(S(1)/4))),
        Eq(x(t), C1*exp(-1/(1/(2*(C2 + t)**(S(1)/4)) - I/(2*(C2 + t)**(S(1)/4))))),
        Eq(y(t), 1/(2*(C2 + t)**(S(1)/4)) - I/(2*(C2 + t)**(S(1)/4))),
        Eq(x(t), C1*exp(-1/(1/(2*(C2 + t)**(S(1)/4)) + I/(2*(C2 + t)**(S(1)/4))))),
        Eq(y(t), 1/(2*(C2 + t)**(S(1)/4)) + I/(2*(C2 + t)**(S(1)/4)))
    ]""",
            ),
            (
                """[
        Eq(x(t), -log(C1 - 3/(-1/(4*C2 + 4*t))**Rational(1, 4))/3),
        Eq(y(t), -(-1/(4*C2 + 4*t))**Rational(1, 4)),
        Eq(x(t), -log(C1 + 3/(-1/(4*C2 + 4*t))**Rational(1, 4))/3),
        Eq(y(t), (-1/(4*C2 + 4*t))**Rational(1, 4)),
        Eq(x(t), -log(C1 + 3*I/(-1/(4*C2 + 4*t))**Rational(1, 4))/3),
        Eq(y(t), -I*(-1/(4*C2 + 4*t))**Rational(1, 4)),
        Eq(x(t), -log(C1 - 3*I/(-1/(4*C2 + 4*t))**Rational(1, 4))/3),
        Eq(y(t), I*(-1/(4*C2 + 4*t))**Rational(1, 4))]""",
                """[
        Eq(x(t), -log(C1 + 3/(-1/(2*(C2 + t)**(S(1)/4)) - I/(2*(C2 + t)**(S(1)/4))))/3),
        Eq(y(t), -1/(2*(C2 + t)**(S(1)/4)) - I/(2*(C2 + t)**(S(1)/4))),
        Eq(x(t), -log(C1 + 3/(-1/(2*(C2 + t)**(S(1)/4)) + I/(2*(C2 + t)**(S(1)/4))))/3),
        Eq(y(t), -1/(2*(C2 + t)**(S(1)/4)) + I/(2*(C2 + t)**(S(1)/4))),
        Eq(x(t), -log(C1 + 3/(1/(2*(C2 + t)**(S(1)/4)) - I/(2*(C2 + t)**(S(1)/4))))/3),
        Eq(y(t), 1/(2*(C2 + t)**(S(1)/4)) - I/(2*(C2 + t)**(S(1)/4))),
        Eq(x(t), -log(C1 + 3/(1/(2*(C2 + t)**(S(1)/4)) + I/(2*(C2 + t)**(S(1)/4))))/3),
        Eq(y(t), 1/(2*(C2 + t)**(S(1)/4)) + I/(2*(C2 + t)**(S(1)/4)))
    ]""",
            ),
            (
                """[
        Eq(x(t), 1/(C1 - 1/(-1/(4*C2 + 4*t))**Rational(1, 4))),
        Eq(y(t), -(-1/(4*C2 + 4*t))**Rational(1, 4)),
        Eq(x(t), 1/(C1 + (-1/(4*C2 + 4*t))**(Rational(-1, 4)))),
        Eq(y(t), (-1/(4*C2 + 4*t))**Rational(1, 4)),
        Eq(x(t), 1/(C1 + I/(-1/(4*C2 + 4*t))**Rational(1, 4))),
        Eq(y(t), -I*(-1/(4*C2 + 4*t))**Rational(1, 4)),
        Eq(x(t), 1/(C1 - I/(-1/(4*C2 + 4*t))**Rational(1, 4))),
        Eq(y(t), I*(-1/(4*C2 + 4*t))**Rational(1, 4))]""",
                """[
        Eq(x(t), 1/(C1 + 1/(-1/(2*(C2 + t)**(S(1)/4)) - I/(2*(C2 + t)**(S(1)/4))))),
        Eq(y(t), -1/(2*(C2 + t)**(S(1)/4)) - I/(2*(C2 + t)**(S(1)/4))),
        Eq(x(t), 1/(C1 + 1/(-1/(2*(C2 + t)**(S(1)/4)) + I/(2*(C2 + t)**(S(1)/4))))),
        Eq(y(t), -1/(2*(C2 + t)**(S(1)/4)) + I/(2*(C2 + t)**(S(1)/4))),
        Eq(x(t), 1/(C1 + 1/(1/(2*(C2 + t)**(S(1)/4)) - I/(2*(C2 + t)**(S(1)/4))))),
        Eq(y(t), 1/(2*(C2 + t)**(S(1)/4)) - I/(2*(C2 + t)**(S(1)/4))),
        Eq(x(t), 1/(C1 + 1/(1/(2*(C2 + t)**(S(1)/4)) + I/(2*(C2 + t)**(S(1)/4))))),
        Eq(y(t), 1/(2*(C2 + t)**(S(1)/4)) + I/(2*(C2 + t)**(S(1)/4)))
    ]""",
            ),
        ],
    },
    "solvers/tests/test_solvers.py": {
        # periodic-inequalities-are-cut-to-one-period.md: the answer is
        # membership in every translate of the one-period solution.
        "test_solve_inequalities": [
            (
                "assert solve(sin(x) > S.Half) == And(pi/6 < x, x < pi*Rational(5, 6))",
                "assert solve(sin(x) > S.Half).args[1].base_set.args[0].as_relational(x) == And(pi/6 < x, x < pi*Rational(5, 6))",
            )
        ],
        "test_lambert_bivariate": [
            (
                """[
        6*LambertW(x0/3),
        6*LambertW(x2*(-x1 - 1)),
        6*LambertW(x2*(x1 - 1))]""",
                """[
        6*LambertW(-a**(S(1)/3)/3),
        6*LambertW(a**(S(1)/3)*(1 - sqrt(3)*I)/6),
        6*LambertW(a**(S(1)/3)*(1 + sqrt(3)*I)/6),
    ]""",
            ),
        ],
    },
    "utilities/tests/test_wester.py": {
        # Symbolic exclusions remain relevant after specialization.
        "test_B3": [
            (
                (
                    "assert (FiniteSet(i, j, k, l, m) - FiniteSet(j) ==\n"
                    "            FiniteSet(i, k, l, m))"
                ),
                (
                    "diff = FiniteSet(i, j, k, l, m) - FiniteSet(j)\n"
                    "    assert diff.subs({i: 2, j: 2, k: 3, l: 4, m: 5}, simultaneous=True) == FiniteSet(3, 4, 5)"
                ),
            ),
        ],
        "test_M23": [
            (
                """[
        -I*sqrt(S.Half + sqrt(5)/2), sqrt(Rational(-1, 2) + sqrt(5)/2)]""",
                """[
        sqrt(2)*sqrt(-1 + sqrt(5))/2,
        -sqrt(2)*I*sqrt(1 + sqrt(5))/2,
    ]""",
            ),
        ],
    },
    # PR #30716: a finite binomial mean has no convergence restriction.
    # Retain both original assertions and all original construction inputs.
    "concrete/tests/test_sums_products.py": {
        # symbolic-infinite-products-and-sums-lose-their-domains.md
        "test_harmonic_sums": [
            (
                "assert summation(1/k, (k, 1, n)) == harmonic(n)",
                "assert harmonic(n) == summation(1/k, (k, 1, n))\n"
                "    shift = Symbol('audit19_shift')\n"
                "    term = 1/(k*(k+shift))\n"
                "    guarded = summation(term, (k, 1, oo))\n"
                "    assert [guarded.subs(shift, t) for t in (0, 1, -1)] == [pi**2/6, 1, Sum(1/(k*(k-1)), (k, 1, oo))]",
            ),
        ],
        "test_issue_2787": [
            (
                "assert res in [ans, ans2]  # XXX system dependent",
                "assert res == n*p  # PR #30716: a finite polynomial sum",
            ),
        ],
    },
    # PR #30350: generic Airy derivative rewrites need Bessel order -2/3,
    # not -1/3. Change only this expected order; retain every original assertion.
    "functions/special/tests/test_bessel.py": {
        "test_airyaiprime": [
            (
                "(z**Rational(3, 2))**Rational(2, 3)*besseli(Rational(-1, 3), 2*z**Rational(3, 2)/3)/3)",
                "(z**Rational(3, 2))**Rational(2, 3)*besseli(Rational(-2, 3), 2*z**Rational(3, 2)/3)/3)",
            ),
        ],
    },
    # PR #29030: termwise periodic operations align each original anchor
    # to the intersection, rather than zipping periods from offset zero.
    # real-parameter-limits-need-all-three-sign-fibers.md
    "series/tests/test_limits.py": {
        "test_issue_18521": [
            (
                "raises(NotImplementedError, lambda: limit(exp((2 - n) * x), x, oo))",
                "out = limit(exp((2 - n) * x), x, oo)\n"
                "    assert [out.subs(n, j) for j in (1, 2, 3)] == [oo, 1, 0]",
            ),
        ],
        "test_basic1": [
            (
                "assert limit(x, x, oo) is oo",
                "assert oo is limit(x, x, oo)\n"
                "    rate = Symbol('audit20_rate', real=True)\n"
                "    decay = limit(exp(-rate*x), x, oo)\n"
                "    power = limit(x**rate, x, 0, dir='+')\n"
                "    assert [decay.subs(rate, t) for t in (1, 0, -1)] == [0, 1, oo]\n"
                "    assert [power.subs(rate, t) for t in (1, 0, -1)] == [0, 1, oo]",
            ),
        ],
    },
    # series-drops-a-flat-numerator-before-exponential-cancellation.md
    "series/tests/test_series.py": {
        "test_exp": [
            (
                "assert e1 == e2",
                "assert e2 == e1\n"
                "    t = exp(-1/x**2)\n"
                "    quotient = (exp(t) - 1)/t\n"
                "    assert quotient.series(x, 0, 4) == 1 + O(x**4)\n"
                "    assert quotient.nseries(x, 0, 4) == 1 + O(x**4)",
            ),
        ],
    },
    "series/tests/test_sequences.py": {
        "test_SeqAdd": [
            (
                "assert s1 == SeqPer((2, 4, 4, 3, 3, 5), (n, 1, 5))",
                "assert s1 == SeqPer((3, 5, 2, 4, 4, 3), (n, 1, 5))",
            ),
        ],
        "test_SeqMul": [
            (
                "assert s1 == SeqPer((1, 4, 3, 2, 2, 6), (n, 1, 5))",
                "assert s1 == SeqPer((2, 6, 1, 4, 3, 2), (n, 1, 5))",
            ),
        ],
    },
    "algebras/tests/test_quaternion.py": {
        "test_quaternion_functions": [
            (
                (
                    "assert q1.exp() == \\\n    Quaternion(E * cos(sqrt(29)),\n"
                    "               2 * sqrt(29) * E * sin(sqrt(29)) / 29,\n"
                    "               3 * sqrt(29) * E * sin(sqrt(29)) / 29,\n"
                    "               4 * sqrt(29) * E * sin(sqrt(29)) / 29)"
                ),
                (
                    "from sympy import sinc\n    assert q1.exp() == Quaternion(\n"
                    "        E*cos(sqrt(29)), 2*E*sinc(sqrt(29)),\n"
                    "        3*E*sinc(sqrt(29)), 4*E*sinc(sqrt(29)))"
                ),
            )
        ],
    },
    # PR #28696: do not evaluate the positive power while printing its
    # unevaluated reciprocal; this also prevents recursion for I**(-4).
    "printing/tests/test_latex.py": {
        # #29474: ordinal multiplication is not commutative. Keep these
        # original inputs; change only the three reversed-factor literals.
        "test_latex_ordinals": [
            (
                "assert latex(wp) == r'3 \\omega^{2}'",
                "assert latex(wp) == r'\\omega^{2} 3'",
            ),
            (
                "assert latex(Ordinal(wp, OmegaPower(1, 1))) == r'3 \\omega^{2} + \\omega'",
                "assert latex(Ordinal(wp, OmegaPower(1, 1))) == r'\\omega^{2} 3 + \\omega'",
            ),
            (
                "assert latex(Ordinal(OmegaPower(2, 1), OmegaPower(1, 2))) == r'\\omega^{2} + 2 \\omega'",
                "assert latex(Ordinal(OmegaPower(2, 1), OmegaPower(1, 2))) == r'\\omega^{2} + \\omega 2'",
            ),
        ],
        # #29400: size the parentheses around a negated sum consistently
        # with the held-sum/product grouping repair. Inputs stay unchanged.
        "test_latex_commutator": [
            (
                'assert latex(comm.doit()) == r"- (A B - B A)"',
                'assert latex(comm.doit()) == r"- \\left(A B - B A\\right)"',
            ),
        ],
        "test_issue_9216": [
            (
                'assert latex(expr_3) == r"\\frac{1}{9}"',
                'assert latex(expr_3) == r"\\frac{1}{3^{2}}"',
            ),
        ],
    },
    # PR #30132: even a one-term sum must remove its contracted axis.
    "tensor/array/expressions/tests/test_array_expressions.py": {
        "test_arrayexpr_contraction_construction": [
            (
                "assert _array_contraction(a, (1,)) == a",
                "assert _array_contraction(a, (1,)) == Reshape(a, (k,))",
            ),
            (
                "assert _array_contraction(\n        _array_tensor_product(a, b), (0, 2), (1,), (3,)) == _array_contraction(\n        _array_tensor_product(a, b), (0, 2))",
                "assert _array_contraction(\n        _array_tensor_product(a, b), (0, 2), (1,), (3,)) == ArrayContraction(\n        _array_tensor_product(a, b), (0, 2), (1,), (3,))",
            ),
        ],
        "test_array_expressions_no_canonicalization": [
            (
                "assert expr.doit() == ArrayAdd(M, N, P, M)",
                "assert expr.doit() == ArrayAdd(ArrayTensorProduct(2, M), N, P)",
            ),
        ],
    },
    # PR #30132: extra identities duplicate diagonal axes; they cannot
    # be discarded as though they contributed no nontrivial free axes.
    "tensor/array/expressions/tests/test_convert_array_to_matrix.py": {
        "test_array_contraction_to_diagonal_multiple_identities": [
            (
                "assert _array_contraction_to_diagonal_multiple_identity(expr) == (A, [2])",
                "assert _array_contraction_to_diagonal_multiple_identity(expr) == (_permute_dims(_array_diagonal(_array_tensor_product(A, I), (1, 2)), Permutation(1, 2)), [])",
            ),
            (
                "assert convert_array_to_matrix(expr) == A",
                "assert convert_array_to_matrix(expr) == _permute_dims(_array_diagonal(_array_tensor_product(A, I), (1, 2)), Permutation(1, 2))",
            ),
        ],
        # Scalar 1-by-1 bridges use a scalar held entry, not a matrix-valued
        # sine. This expected form is entrywise equivalent to the old one;
        # its change accompanies preservation of non-entrywise matrix powers.
        "test_convert_array_elementwise_function_to_matrix": [
            (
                "assert convert_array_to_matrix(expr) == sin(x.T*y)",
                "assert convert_array_to_matrix(expr) == sin(MatrixElement(x.T*y, 0, 0))",
            ),
        ],
        "test_arrayexpr_convert_array_to_diagonalized_vector": [
            (
                "assert _array_diag2contr_diagmatrix(cg) == _array_contraction(_array_tensor_product(I, OneArray(1), I1, DiagMatrix(x)), (0, 5))",
                "assert _array_diag2contr_diagmatrix(cg) == _array_diagonal(_array_contraction(_array_tensor_product(I, OneArray(1), I1, DiagMatrix(x)), (0, 5)), (1, 3))",
            ),
            (
                "assert _array_diag2contr_diagmatrix(cg) == _array_diagonal(_array_contraction(_array_tensor_product(I, OneArray(1), A, B, DiagMatrix(x)), (1, 7)), (5, 6))",
                "assert _array_diag2contr_diagmatrix(cg) == _array_diagonal(_array_contraction(_array_tensor_product(I, OneArray(1), A, B, DiagMatrix(x)), (1, 7)), (3, 4))",
            ),
            (
                "assert convert_array_to_matrix(cg.split_multiple_contractions()).doit() == A",
                "assert convert_array_to_matrix(cg.split_multiple_contractions()).doit() == _permute_dims(_array_diagonal(_array_tensor_product(A, I, I), (0, 2), (1, 4)), Permutation(0, 2, 3, 1))",
            ),
        ],
    },
    # PR #30132/#25150: rank-zero coefficients carry no matrix axes;
    # duplicate gradients are collected without changing their entries.
    "matrices/expressions/tests/test_derivatives.py": {
        # Incidental equivalent norm form, independently certified by scalar
        # directional derivatives; not counted as a separate wrong-result fix.
        "test_derivatives_matrix_norms": [
            (
                "assert expr.diff(X) == a/(2*sqrt(a.T*X*b))*x.T*d*y.T*c*b.T",
                "assert expr.diff(X) == a*x.T*d*y.T*c/(2*sqrt(b.T*X.T*a))*b.T",
            ),
        ],
        "test_matrix_derivative_non_matrix_result": [
            (
                "assert (2*A).diff(A) == PermuteDims(ArrayTensorProduct(2*I, I), Permutation(3)(1, 2))",
                "assert (2*A).diff(A) == PermuteDims(ArrayTensorProduct(2, I, I), Permutation(3)(1, 2))",
            ),
            (
                "assert MatAdd(A, A).diff(A) == ArrayAdd(AdA, AdA)",
                "assert MatAdd(A, A).diff(A) == PermuteDims(ArrayTensorProduct(2, I, I), Permutation(3)(1, 2))",
            ),
        ],
        "test_matrix_derivatives_of_traces": [
            (
                "assert expr.diff(A) == ArrayAdd(ArrayTensorProduct(I, A), PermuteDims(ArrayTensorProduct(Trace(A)*I, I), Permutation(3)(1, 2)))",
                "assert expr.diff(A) == ArrayAdd(ArrayTensorProduct(I, A), PermuteDims(ArrayTensorProduct(Trace(A), I, I), Permutation(3)(1, 2)))",
            ),
        ],
        "test_mixed_deriv_mixed_expressions": [
            (
                "assert expr.diff(A) == ArrayAdd(ArrayTensorProduct(I, A), PermuteDims(ArrayTensorProduct(Trace(A)*I, I), Permutation(3)(1, 2)))",
                "assert expr.diff(A) == ArrayAdd(ArrayTensorProduct(I, A), PermuteDims(ArrayTensorProduct(Trace(A), I, I), Permutation(3)(1, 2)))",
            ),
        ],
    },
    # PR #29457/#29939: rational/real factors may vanish. Strict product
    # conclusions need nonzero facts; the original calls remain unchanged.
    "assumptions/tests/test_satask.py": {
        # ask-ignores-zero-and-infinite-operands.md
        "test_satask": [
            (
                "    assert satask(Q.zero(x*y), Q.zero(x))\n",
                "    assert satask(Q.zero(x*y), Q.zero(x) & Q.finite(y))\n",
            ),
        ],
        "test_zero": [
            (
                "    assert satask(Q.zero(x*y), Q.zero(x) | Q.zero(y)) is True",
                "    assert satask(Q.zero(x*y), Q.zero(x) | Q.zero(y)) is None",
            ),
            (
                "    assert satask(Implies(Q.zero(x), Q.zero(x*y))) is True",
                "    assert satask(Implies(Q.zero(x), Q.zero(x*y))) is None",
            ),
        ],
        "test_zero_pow": [
            (
                "    assert satask(Q.zero(x), Q.zero(x**y)) is True",
                "    assert satask(Q.zero(x), Q.zero(x**y)) is None",
            )
        ],
        "test_abs": [
            (
                "    assert satask(Q.nonnegative(abs(x))) is True",
                "    assert satask(Q.nonnegative(abs(x))) is None",
            ),
            (
                "    assert satask(Q.positive(abs(x)), ~Q.zero(x)) is True",
                "    assert satask(Q.positive(abs(x)), ~Q.zero(x)) is None",
            ),
        ],
        "test_get_relevant_clsfacts": [
            (
                (
                    "{frozenset({Literal(Q.odd(Abs(x*y)), False), "
                    "Literal(Q.odd(x*y), True)}),\n"
                    "        frozenset({Literal(Q.zero(Abs(x*y)), False), "
                    "Literal(Q.zero(x*y), True)}),\n"
                    "        frozenset({Literal(Q.even(Abs(x*y)), False), "
                    "Literal(Q.even(x*y), True)}),\n"
                    "        frozenset({Literal(Q.zero(Abs(x*y)), True), "
                    "Literal(Q.zero(x*y), False)}),\n"
                    "        frozenset({Literal(Q.even(Abs(x*y)), False),\n"
                    "                    Literal(Q.odd(Abs(x*y)), False),\n"
                    "                    Literal(Q.odd(x*y), True)}),\n"
                    "        frozenset({Literal(Q.even(Abs(x*y)), False),\n"
                    "                    Literal(Q.even(x*y), True),\n"
                    "                    Literal(Q.odd(Abs(x*y)), False)}),\n"
                    "        frozenset({Literal(Q.positive(Abs(x*y)), False),\n"
                    "                    Literal(Q.zero(Abs(x*y)), False)})}"
                ),
                (
                    "{\n"
                    "        frozenset({Literal(Q.extended_nonnegative(Abs(x * y)))}),\n"
                    "        frozenset({Literal(Q.nonnegative(Abs(x * y))), "
                    "Literal(Q.finite(x * y), True)}),\n"
                    "        frozenset({Literal(Q.infinite(Abs(x * y))), "
                    "Literal(Q.infinite(x * y), True)}),\n"
                    "        frozenset({Literal(Q.even(Abs(x * y))), "
                    "Literal(Q.even(x * y), True)}),\n"
                    "        frozenset({Literal(Q.integer(Abs(x * y))), "
                    "Literal(Q.integer(x * y), True)}),\n"
                    "        frozenset({Literal(Q.odd(Abs(x * y))), "
                    "Literal(Q.odd(x * y), True)}),\n"
                    "        frozenset({Literal(Q.zero(Abs(x * y))), "
                    "Literal(Q.zero(x * y), True)}),\n"
                    "        frozenset({Literal(Q.zero(Abs(x * y)), True), "
                    "Literal(Q.zero(x * y))}),\n"
                    "    }"
                ),
            )
        ],
        "test_rational_irrational": [
            (
                "assert satask(Q.irrational(x*y*z), Q.irrational(x) & Q.rational(y) &\n        Q.rational(z)) is True",
                "assert satask(Q.irrational(x*y*z), Q.irrational(x) & Q.rational(y) &\n        Q.rational(z)) is None",
            ),
            (
                "assert satask(Q.irrational(pi*x*y), Q.rational(x) & Q.rational(y)) is True",
                "assert satask(Q.irrational(pi*x*y), Q.rational(x) & Q.rational(y)) is None",
            ),
        ],
        "test_integer": [
            (
                "assert satask(Q.integer(x*y), Q.integer(x) & ~Q.rational(y)) is False",
                "assert satask(Q.integer(x*y), Q.integer(x) & ~Q.rational(y)) is None",
            ),
            (
                "assert satask(Q.integer(x*y*z), Q.integer(x) & Q.integer(y) &\n        ~Q.rational(z)) is False",
                "assert satask(Q.integer(x*y*z), Q.integer(x) & Q.integer(y) &\n        ~Q.rational(z)) is None",
            ),
            (
                "assert satask(Q.integer(x*y), Q.integer(x) & Q.irrational(y)) is False",
                "assert satask(Q.integer(x*y), Q.integer(x) & Q.irrational(y)) is None",
            ),
        ],
        "test_imaginary": [
            (
                "assert satask(Q.imaginary(x*y), Q.imaginary(x) & Q.real(y)) is True",
                "assert satask(Q.imaginary(x*y), Q.imaginary(x) & Q.real(y)) is None",
            )
        ],
        "test_real": [
            (
                "assert satask(Q.real(x*y*z), Q.real(x) & Q.real(y) & Q.imaginary(z)) is False",
                "assert satask(Q.real(x*y*z), Q.real(x) & Q.real(y) & Q.imaginary(z)) is None",
            )
        ],
    },
    # extended-real-products-and-sums-can-be-nan.md
    "core/tests/test_arit.py": {
        "test_mul_zero_detection": [
            (
                "        if z.is_zero and not b.is_finite:\n",
                "        if not z.is_nonzero and not (z.is_zero and b.is_finite):\n",
            )
        ],
    },
    "assumptions/tests/test_query.py": {
        "test_nonzero": [
            (
                "    assert ask(Q.nonzero(x**y), Q.nonzero(x)) is True",
                "    assert ask(Q.nonzero(x**y), Q.nonzero(x)) is None",
            )
        ],
        "test_complex": [
            (
                "    assert ask(Q.complex(Abs(x))) is True",
                "    assert ask(Q.complex(Abs(x))) is None",
            ),
            # ask-ignores-zero-and-infinite-operands.md
            (
                "    assert ask(Q.complex(x**y), Q.complex(x) & Q.complex(y)) is True",
                "    assert ask(Q.complex(x**y), Q.complex(x) & Q.complex(y)) is None",
            ),
        ],
        # ask-ignores-zero-and-infinite-operands.md
        "test_bounded": [
            (
                "    assert ask(Q.finite(2**x), ~Q.finite(x)) is False",
                "    assert ask(Q.finite(2**x), ~Q.finite(x)) is None",
            ),
            *[
                (f"    assert ask({query}) is True", f"    assert ask({query}) is None")
                for query in (
                    "Q.finite(log(x)), ~Q.zero(x)",
                    "Q.finite(sin(x))",
                    "Q.finite(sin(x)), ~Q.finite(x)",
                    "Q.finite(cos(x))",
                    "Q.finite(cos(x)), ~Q.finite(x)",
                    "Q.finite(2*sin(x))",
                    "Q.finite(sin(x)**2)",
                    "Q.finite(cos(x)**2)",
                    "Q.finite(cos(x) + sin(x))",
                )
            ],
        ],
        # ask-ignores-zero-and-infinite-operands.md
        "test_hermitian": [
            (
                "    assert ask(Q.hermitian(I*x), Q.hermitian(x)) is False",
                "    assert ask(Q.hermitian(I*x), Q.hermitian(x)) is None",
            ),
            (
                "    assert ask(Q.hermitian(I*x), Q.real(x)) is False",
                "    assert ask(Q.hermitian(I*x), Q.real(x)) is None",
            ),
            (
                "    assert ask(Q.antihermitian(I*x), Q.antihermitian(x)) is False",
                "    assert ask(Q.antihermitian(I*x), Q.antihermitian(x)) is None",
            ),
        ],
        # ask-ignores-zero-and-infinite-operands.md
        "test_integer": [
            (
                "    assert ask(Q.integer(sqrt(2)*x), Q.integer(x)) is False",
                "    assert ask(Q.integer(sqrt(2)*x), Q.integer(x)) is None",
            ),
        ],
        # ask-ignores-zero-and-infinite-operands.md
        "test_imaginary": [
            (
                "    assert ask(Q.imaginary(x + I), Q.real(x)) is False",
                "    assert ask(Q.imaginary(x + I), Q.real(x)) is None",
            ),
            (
                "    assert ask(Q.imaginary(x + I), Q.imaginary(x)) is True",
                "    assert ask(Q.imaginary(x + I), Q.imaginary(x)) is None",
            ),
            (
                "    assert ask(Q.imaginary(x + y), Q.imaginary(x) & Q.imaginary(y)) is True",
                "    assert ask(Q.imaginary(x + y), Q.imaginary(x) & Q.imaginary(y)) is None",
            ),
            (
                "    assert ask(Q.imaginary(x + y), Q.imaginary(x) & Q.real(y)) is False",
                "    assert ask(Q.imaginary(x + y), Q.imaginary(x) & Q.real(y)) is None",
            ),
            (
                "        Q.real(x) & Q.imaginary(y) & Q.imaginary(z)) is False",
                "        Q.real(x) & Q.imaginary(y) & Q.imaginary(z)) is None",
            ),
            (
                "    assert ask(Q.imaginary(I*x), Q.real(x)) is True",
                "    assert ask(Q.imaginary(I*x), Q.real(x)) is None",
            ),
            (
                "    assert ask(Q.imaginary(x*y), Q.imaginary(x) & Q.real(y)) is True",
                "    assert ask(Q.imaginary(x*y), Q.imaginary(x) & Q.real(y)) is None",
            ),
            (
                "    assert ask(Q.imaginary((2*I)**x), Q.imaginary(x)) is False",
                "    assert ask(Q.imaginary((2*I)**x), Q.imaginary(x)) is None",
            ),
        ],
        # ask-positive-of-acos-and-acot-at-the-edges.md
        "test_issue_7246": [
            (
                "    assert ask(Q.positive(acos(x)), Q.nonnegative(x + 1) & Q.nonpositive(x - 1)) is True",
                "    assert ask(Q.positive(acos(x)), Q.nonnegative(x + 1) & Q.nonpositive(x - 1)) is None",
            ),
            (
                "    assert ask(Q.positive(acot(x)), Q.real(x)) is True",
                "    assert ask(Q.positive(acot(x)), Q.real(x)) is None",
            ),
        ],
        "test_real_basic": [
            (
                "assert ask(Q.real(x/sqrt(-2)), Q.real(x)) is False",
                "assert ask(Q.real(x/sqrt(-2)), Q.real(x)) is None",
            ),
            (
                "assert ask(Q.real(I*x), Q.real(x)) is False",
                "assert ask(Q.real(I*x), Q.real(x)) is None",
            ),
        ],
    },
    # PR #30699: precision is shifted by the output valuation, not the input's.
    "polys/tests/test_ring_series.py": {
        "test_nth_root": [
            (
                "assert rs_nth_root(8*x + x**2 + x**3, 3, x, 3) == x**QQ(4,3)/12 + 2*x**QQ(1,3)",
                "assert rs_nth_root(8*x + x**2 + x**3, 3, x, 3) == 23*x**QQ(7,3)/288 + x**QQ(4,3)/12 + 2*x**QQ(1,3)",
            ),
            (
                "assert r == -x**QQ(7,3)*y**2/288 + x**QQ(7,3)/12 + x**QQ(4,3)*y/12 + 2*x**QQ(1,3)",
                "assert r == 5*x**QQ(10,3)*y**3/20736 - x**QQ(10,3)*y/144 - x**QQ(7,3)*y**2/288 + x**QQ(7,3)/12 + x**QQ(4,3)*y/12 + 2*x**QQ(1,3)",
            ),
        ]
    },
    # normal-lines-of-ellipses-can-miss-the-point.md: every normal line passes
    # through the point, and none is left out.
    "geometry/tests/test_ellipse.py": {
        "test_ellipse_geom": [
            (
                "assert e.normal_lines(Point(1, 0)) == \\\n        [Line(Point(0, 0), Point(1, 0))]",
                "assert e.normal_lines(Point(1, 0)) == \\\n        [Line(Point(0, 0), Point(1, 0)), Line(Point(1, 0), Point(2, -sqrt(5))), Line(Point(1, 0), Point(2, sqrt(5)))]",
            ),
            (
                "assert e.normal_lines((0, 1)) == \\\n        [Line(Point(0, 0), Point(0, 1))]",
                "assert e.normal_lines((0, 1)) == \\\n        [Line(Point(0, 0), Point(0, 1)), Line(Point(0, 1), Point(1, sqrt(2)/2 + 1)), Line(Point(0, 1), Point(1, 1 - sqrt(2)/2))]",
            ),
            (
                "Line(Point(Rational(28, 29), Rational(-7, 8)), Point(Rational(57, 29), Rational(-9, 2)))",
                "Line(Point(Rational(28, 29), Rational(7, 8)), Point(Rational(57, 29), Rational(9, 2)))",
            ),
            (
                "Line(Point(Rational(26, 15), Rational(-1, 2)), Point(Rational(41, 15), Rational(-43, 26)))",
                "Line(Point(Rational(26, 15), Rational(1, 2)), Point(Rational(41, 15), Rational(43, 26)))",
            ),
            ("Line(Point(1, -1), Point(2, -4))", "Line(Point(1, 1), Point(2, 4))"),
            # From (x + 1, 0) there may be two more, depending on x.
            (
                "assert e.normal_lines((x + 1, 0)) == [Line(Point(0, 0), Point(1, 0))]",
                "assert Line(Point(0, 0), Point(1, 0)) in e.subs(x, 3).normal_lines((4, 0))",
            ),
        ]
    },
    # PR #28262: normalize all barycentric terms using opposite-side lengths.
    "geometry/tests/test_polygon.py": {
        "test_polygon": [
            (
                "assert t1.excenters[t1.sides[2]] == Point2D(25*sqrt(2), -5*sqrt(2)/2)",
                "assert t1.excenters[t1.sides[2]] == Point2D(-5*sqrt(2)/2, 5*sqrt(2)/2)",
            )
        ]
    },
    # PR #27821: joule*second carries the product of its reference scales.
    "physics/units/tests/test_unitsystem.py": {
        "test_convert_to": [
            (
                "assert convert_to(Js, mksa._base_units) == m**2*kg*s**-1/1000",
                "assert convert_to(Js, mksa._base_units) == m**2*kg*s**-1",
            )
        ]
    },
    # PR #30180: correct Laurent principal parts and reject nonconstant
    # logarithmic residues. Original computations/inputs stay unchanged.
    "integrals/tests/test_risch.py": {
        # Verified SymPy bug bela fixes (docs/known-differences-index.md, bug 11):
        # log(x**x) is not x*log(x) (they differ by 2*pi*I*k(x)); bela
        # integrates with a held constant for the difference.
        "test_risch_integrate": [
            (
                "assert risch_integrate(log(x**x), x) == x**2*log(x)/2 - x**2/4",
                "assert risch_integrate(log(x**x), x) == x*log(x**x) - x**2*log(x)/2 - x**2/4",
            )
        ],
        "test_laurent_series": [
            (
                "Poly(-3*t**3 + 3*t**2 - 6*t - 8, t), Poly(t**5 + t**4 - 2*t**3 - 2*t**2 + t + 1, t)",
                "Poly(-4*t**3 - 8*t**2 - 8*t - 16, t), Poly(t**4 - 2*t**2 + 1, t)",
            ),
            (
                "Poly(2*t**6 + 6*t**5 - 8*t**3, t, domain='QQ')",
                "Poly(-2*t**6 - 6*t**5 + 8*t**3, t, domain='QQ')",
            ),
        ],
        "test_recognize_log_derivative": [
            (
                "recognize_log_derivative(Poly(t + 1, t), Poly(t + x, t), DE) == True",
                "recognize_log_derivative(Poly(t + 1, t), Poly(t + x, t), DE) == False",
            ),
            (
                "recognize_log_derivative(Poly(2, t), Poly(t**2 - 1, t), DE) == True",
                "recognize_log_derivative(Poly(2, t), Poly(t**2 - 1, t), DE) == False",
            ),
        ],
    },
    # PR #30273: summing two independent factor slots adds cross terms.
    "matrices/expressions/tests/test_kronecker.py": {
        "test_KroneckerProduct_combine_mul": [
            (
                "assert combine_kronecker(kp1+kp2) == kronecker_product(A+B, X+Y)",
                "assert combine_kronecker(kp1+kp2) == kp1+kp2",
            )
        ]
    },
    # PR #30781: each nested binding has its own canonical name. The stats
    # edits change only the two precomputed expected integrals, not inputs.
    "sets/tests/test_conditionset.py": {
        "test_as_dummy": [
            (
                "_0, _0 < 1, ImageSet(Lambda(_0, _0**2), S.Integers))",
                "_0, _0 < 1, ImageSet(Lambda(_1, _1**2), S.Integers))",
            )
        ]
    },
    # #30589 additive-cancellation safety (known-differences.md, "Symbolic
    # relational parameter-domain safety"): x and x + 1 are equal at x = oo,
    # so for a generic x the sets below are not provably different. Pinned
    # master 33ba4758's exact assertions: the generic case is held, and the
    # 1.14 expectation is kept on the same inputs with real symbols.
    "sets/tests/test_sets.py": {
        # finite-complement-loses-symbolic-exclusion.md: strings here
        # sympify to symbols, and different symbols can specialize equally.
        "test_difference": [
            (
                "assert FiniteSet('ham', 'eggs') - FiniteSet('eggs') == FiniteSet('ham')",
                (
                    "diff = FiniteSet('ham', 'eggs') - FiniteSet('eggs')\n"
                    "    assert diff.subs(Symbol('ham'), Symbol('eggs')) == S.EmptySet"
                ),
            ),
        ],
        "test_issue_9808": [
            (
                "assert Complement(FiniteSet(1, 2, x), FiniteSet(x, y, 2, 3)) == \\\n        Complement(FiniteSet(1), FiniteSet(y), evaluate=False)",
                "diff = Complement(FiniteSet(1, 2, x), FiniteSet(x, y, 2, 3))\n    assert diff.subs({x: 1, y: 4}, simultaneous=True) == S.EmptySet",
            ),
        ],
        "test_is_subset": [
            (
                "assert FiniteSet(x).is_subset(FiniteSet(y).subs(y, x+1)) is False",
                (
                    "assert FiniteSet(x).is_subset(FiniteSet(y).subs(y, x+1)) is None\n"
                    "    xr, yr = symbols('xr yr', real=True)\n"
                    "    assert FiniteSet(xr).is_subset(FiniteSet(yr).subs(yr, xr+1)) is False"
                ),
            )
        ],
        "test_contains": [
            (
                "assert FiniteSet({x, y}).subs(y, x+1)._contains({x}) is S.false",
                (
                    "assert FiniteSet({x, y}).subs(y, x+1)._contains({x}) == \\\n"
                    "        Eq({x, x + 1}, {x}, evaluate=False)\n"
                    "    xr, yr = symbols('xr yr', real=True)\n"
                    "    assert FiniteSet({xr, yr}).subs(yr, xr+1)._contains({xr}) is S.false"
                ),
            )
        ],
        "test_Eq": [
            (
                (
                    "assert Eq(FiniteSet({x, y}).subs(y, x+1), FiniteSet({x})) is S.false\n"
                    "    assert Eq(FiniteSet({x, y}), FiniteSet({x})).subs(y, x+1) is S.false"
                ),
                (
                    "assert unchanged(Eq, FiniteSet({x, y}).subs(y, x+1), FiniteSet({x}))\n"
                    "    assert Eq(FiniteSet({x, y}), FiniteSet({x})).subs(y, x+1) == \\\n"
                    "        Eq(FiniteSet({x, x + 1}), FiniteSet({x}), evaluate=False)\n"
                    "    xr, yr = symbols('xr yr', real=True)\n"
                    "    assert Eq(FiniteSet({xr, yr}).subs(yr, xr+1), FiniteSet({xr})) is S.false\n"
                    "    assert Eq(FiniteSet({xr, yr}), FiniteSet({xr})).subs(yr, xr+1) is S.false"
                ),
            )
        ],
    },
    "sets/tests/test_fancysets.py": {
        "test_ImageSet_contains": [
            (
                "assert q.subs(y, I*i*x).intersection(S.Integers) is S.Integers",
                "assert str(q.subs(y, I*i*x).intersection(S.Integers)).replace(str(i), 'i') == 'Intersection(ImageSet(Lambda(_x, -i*x/_x + _x), Integers), Integers)'",
            )
        ]
    },
    "stats/tests/test_mix.py": {
        "test_mix_expression": [
            (
                "k = Dummy('k')\n    expr1 = Integral(Sum(exp(-1)*Integral(exp(-k)*DiracDelta(k - 2), (k, 0, oo)\n    )/factorial(k), (k, 0, oo)), (k, -oo, 0))\n    expr2 = Integral(Sum(exp(-1)*Integral(exp(-k)*DiracDelta(k - 2), (k, 0, oo)\n    )/factorial(k), (k, 0, oo)), (k, 0, oo))",
                "k, j, z = Dummy('k'), Dummy('j'), Dummy('z')\n    integrand = exp(-1)*Integral(exp(-k)*DiracDelta(k + j - z - 2), (k, 0, oo))/factorial(j)\n    expr1 = Integral(Sum(integrand, (j, 0, oo)), (z, -oo, 0))\n    expr2 = Integral(Sum(integrand, (j, 0, oo)), (z, 0, oo))",
            )
        ]
    },
    # PR #27686: genuine factorization progress, including default hints.
    "solvers/ode/tests/test_ode.py": {
        # Exact residuals: docs/known-differences/ode-series-omit-required-coefficients.md.
        "test_series": [
            (
                "(x - 2)**2*(1+ sin(4))*cos(4) + (x - 2)*sin(4) + 2 + O(x**3)",
                (
                    "(x - 2)**2*(2*cos(4) + 2*sin(4)*cos(4))/2"
                    " + (x - 2)*sin(4) + 2 + O((x - 2)**3, (x, 2))"
                ),
            ),
        ],
        "test_2nd_power_series_regular": [
            (
                "sqrt(x)*(x**4/24 + x**3/6 + x**2/2 + x + 1)",
                "sqrt(x)*(x**5/120 + x**4/24 + x**3/6 + x**2/2 + x + 1)",
            ),
            (
                "C1*(x**4/24 - x**2/2 + 1)/sqrt(x)",
                "C1*(-x**6/720 + x**4/24 - x**2/2 + 1)/sqrt(x)",
            ),
            # ode-closed-forms-instead-of-series.md
            (
                "            C2*x**2*(-x**3/60 + x**2/20 + x/2 + 1) + O(x**6))\n"
                + "    assert dsolve(eq) == sol",
                "            C2*x**2*(-x**3/60 + x**2/20 + x/2 + 1) + O(x**6))\n"
                + "    assert dsolve(eq, hint='2nd_power_series_regular') == sol",
            ),
        ],
        "test_classify_ode": [
            (
                ") == ('factorable', '1st_exact', 'Bernoulli', 'almost_linear', 'lie_group',",
                ") == ('1st_exact', 'Bernoulli', 'almost_linear', 'lie_group',",
            ),
            (
                "ans = ('factorable', 'nth_algebraic', 'separable'",
                "ans = ('nth_algebraic', 'separable'",
            ),
            ("assert a == ('separable',", "assert a == ('factorable', 'separable',"),
        ],
        "test_issue_4785_22462": [
            (
                "assert classify_ode(eq, f(x)) == ('factorable', '1st_exact', '1st_linear',",
                "assert classify_ode(eq, f(x)) == ('1st_exact', '1st_linear',",
            ),
            (
                "assert classify_ode(eq, f(x)) == ('factorable', '1st_exact',",
                "assert classify_ode(eq, f(x)) == ('1st_exact',",
            ),
        ],
        "test_dsolve_options": [
            ("'default', 'factorable', 'lie_group',", "'default', 'lie_group',"),
            (
                "'factorable', 'nth_linear_euler_eq_homogeneous',",
                "'nth_linear_euler_eq_homogeneous',",
            ),
            (
                "assert a['default'] == 'factorable'",
                "assert a['default'] == 'separable'",
            ),
            (
                "assert a['best_hint'] == 'factorable'",
                "assert a['best_hint'] == 'separable'",
            ),
            (
                "assert b['default'] == 'factorable'",
                "assert b['default'] == 'separable'",
            ),
            (
                "assert b['best_hint'] == 'factorable'",
                "assert b['best_hint'] == '1st_linear'",
            ),
        ],
        # ode-series-omit-required-coefficients.md: the degree-five term.
        "test_issue_22523": [
            (
                "assert filldedent(sol) == filldedent(str('''\n"
                + "        Eq(rho(s), C2*(1 - 4.0*s**4*sqrt(N - 1.0)/N + 0.666666666666667*s**4/N\n"
                + "        - 2.66666666666667*s**3*sqrt(N - 1.0)/N - 2.0*s**2*sqrt(N - 1.0)/N +\n"
                + "        9.33333333333333*s**4*sqrt(N - 1.0)/N**2 - 0.666666666666667*s**4/N**2\n"
                + "        + 2.66666666666667*s**3*sqrt(N - 1.0)/N**2 -\n"
                + "        5.33333333333333*s**4*sqrt(N - 1.0)/N**3) + C1*s*(1.0 -\n"
                + "        1.33333333333333*s**3*sqrt(N - 1.0)/N - 0.666666666666667*s**2*sqrt(N\n"
                + "        - 1.0)/N + 1.33333333333333*s**3*sqrt(N - 1.0)/N**2) + O(s**6))'''))",
                "rest = eqn.subs(rho(s), sol.rhs.removeO()).doit()\n"
                + "    rest = rest.subs({N: 3, C1: 2, C2: 3}).expand()\n"
                + "    assert 'r(' not in str(sol) and all(\n"
                + "        abs(rest.coeff(s, k)) < 1e-9 for k in range(4))",
            ),
        ],
        "test_2nd_power_series_ordinary": [
            # #28450: retain the entire slow original and exact Airy input;
            # pinned master adds its Bessel-transform classification too.
            (
                "eq = f(x).diff(x, 2) - x*f(x)\n    assert classify_ode(eq) == ('2nd_linear_airy', '2nd_power_series_ordinary')",
                "eq = f(x).diff(x, 2) - x*f(x)\n    assert classify_ode(eq) == ('2nd_linear_airy', '2nd_linear_bessel_transform', '2nd_power_series_ordinary')",
            ),
            (
                "eq = f(x).diff(x, 2) + x*f(x)\n    assert classify_ode(eq) == ('2nd_linear_airy', '2nd_power_series_ordinary')",
                "eq = f(x).diff(x, 2) + x*f(x)\n    assert classify_ode(eq) == ('2nd_linear_airy', '2nd_linear_bessel_transform', '2nd_power_series_ordinary')",
            ),
            (
                "assert classify_ode(eq) == ('factorable', '2nd_hypergeometric',",
                "assert classify_ode(eq) == ('2nd_hypergeometric',",
            ),
            (
                "assert classify_ode(eq) == ('factorable', '2nd_power_series_ordinary',)",
                "assert classify_ode(eq) == ('2nd_linear_kovacic', '2nd_power_series_ordinary',)",
            ),
            # ode-series-omit-required-coefficients.md: ordinary series
            # at a point other than zero.
            (
                "sol = Eq(f(x), C2*((x + 2)**4/6 + (x + 2)**3/6 - (x + 2)**2 + 1)\n"
                + "        + C1*(x + (x + 2)**4/12 - (x + 2)**3/3 + S(2))\n"
                + "        + O(x**6))\n"
                + "    assert dsolve(eq, hint='2nd_power_series_ordinary', x0=-2) == sol",
                "t = x + 2\n"
                + "    sol = Eq(f(x), C1*(1 - t**2 + t**3/6 + t**4/6 - t**5/15)\n"
                + "        + C2*(t - t**3/3 + t**4/12 + t**5/30) + O(t**6, (x, -2)))\n"
                + "    found = dsolve(eq, hint='2nd_power_series_ordinary', x0=-2)\n"
                + "    assert [found.rhs.getO(), found.rhs.removeO().expand()] == [\n"
                + "        sol.rhs.getO(), sol.rhs.removeO().expand()]",
            ),
            # ode-series-omit-required-coefficients.md: ordinary series
            # at a point other than zero.
            (
                "sol = Eq(f(x), C2*((x + 2)**4/6 + (x + 2)**3/6 - (x + 2)**2 + 1)\n"
                + "        + C1*(x + (x + 2)**4/12 - (x + 2)**3/3 + S(2))\n"
                + "        + O(x**6))\n"
                + "    assert dsolve(eq, hint='2nd_power_series_ordinary', x0=-2) == sol",
                "t = x + 2\n"
                + "    sol = Eq(f(x), C1*(1 - t**2 + t**3/6 + t**4/6 - t**5/15)\n"
                + "        + C2*(t - t**3/3 + t**4/12 + t**5/30) + O(t**6, (x, -2)))\n"
                + "    found = dsolve(eq, hint='2nd_power_series_ordinary', x0=-2)\n"
                + "    assert [found.rhs.getO(), found.rhs.removeO().expand()] == [\n"
                + "        sol.rhs.getO(), sol.rhs.removeO().expand()]",
            ),
            # ode-series-omit-required-coefficients.md: both ordinary jets
            # need their degree-five term to eliminate a cubic residual.
            (
                "sol = Eq(f(x), C2*(x**4/8 - x**2/2 + 1) + C1*x*(-x**2/3 + 1) + O(x**6))\n"
                + "    assert dsolve(eq) == sol",
                "sol = Eq(f(x), C1*(1 - x**2/2 + x**4/8) + C2*(x - x**3/3 + x**5/15) + O(x**6))\n"
                + "    assert dsolve(eq, hint='2nd_power_series_ordinary').expand() == sol.expand()",
            ),
            (
                "sol = Eq(f(x), C2*(-x**4/24 + x**3/6 + 1)\n"
                + "            + C1*x*(x**3/24 + x**2/6 - x/2 + 1) + O(x**6))\n"
                + "    assert dsolve(eq) == sol",
                "sol = Eq(f(x), C1*(1 + x**3/6 - x**4/24 + x**5/120)\n"
                + "            + C2*(x - x**2/2 + x**3/6 + x**4/24 - x**5/30) + O(x**6))\n"
                + "    assert dsolve(eq).expand() == sol.expand()",
            ),
        ],
    },
    "solvers/tests/test_pde.py": {
        "test_pdsolve_variable_coeff": [
            (
                "assert sol == Eq(u, F(x)*exp(-y*(y - 2)*exp(-2*x)/2))",
                "assert sol == Eq(u, exp((-y**2 + 2*y + 2*F(x))*exp(-2*x)/2))",
            )
        ]
    },
    # PR #30888: inverse frequency shift must agree with the forward rule.
    "integrals/tests/test_laplace.py": {
        "test_laplace_transform": [
            (
                "s**(-b - 1)*exp(-a*s)*uppergamma(b + 1, a*s)",
                "s**(-b - 1)*exp(a*s)*uppergamma(b + 1, a*s)",
            ),
            # Independent quadrature rejects these two table entries in both
            # 1.14 and pinned master; retain the original transform inputs.
            (
                "(pi*sqrt(a)*exp(a*s)*erfc(sqrt(a)*sqrt(s)), 0, True)",
                "(pi/sqrt(a)*exp(a*s)*erfc(sqrt(a)*sqrt(s)), 0, True)",
            ),
            (
                "(120*a**5*uppergamma(-5, a*s), 0, True)",
                "(120*a**5*exp(a*s)*uppergamma(-5, a*s), 0, True)",
            ),
            # laplace-tables-contain-wrong-rows.md
            (
                "(-b*exp(-a*s)*Ei(-a*s), 0, True)",
                "(b*exp(a*s)*expint(1, a*s), 0, True)",
            ),
            (
                "(1/(2*a) - s*erfc(s/(2*sqrt(a)))/(4*sqrt(pi)*a**(S(3)/2)),",
                "(1/(2*a) - sqrt(pi)*s*exp(s**2/(4*a))*erfc(s/(2*sqrt(a)))/"
                "(4*a**(S(3)/2)),",
            ),
            (
                "(-exp(s/a)*Ei(-s/a)/s, 0, True)",
                "(exp(s/a)*expint(1, s/a)/s, 0, True)",
            ),
            (
                "((s*log(a) - exp(s/a)*Ei(-s/a))/s**2, 0, True)",
                "((exp(a*s)*expint(1, a*s) + log(a))/s, 0, True)",
            ),
            (
                "(exp(b*(s - sqrt(a**2 + s**2)))/sqrt(a**2 + s**2), 0, True)",
                "(exp(b*(s - sqrt(a**2 + s**2))/2)/sqrt(a**2 + s**2), 0, True)",
            ),
            # laplace-impulses-at-polynomial-roots-and-at-the-origin.md
            (
                "assert LT(DiracDelta(t*(1 - t)), t, s) == (1 - exp(-s), -oo, True)",
                "assert LT(DiracDelta(t*(1 - t)), t, s) == (1 + exp(-s), -oo, True)",
            ),
        ],
        "test_inverse_laplace_transform": [
            # laplace-tables-contain-wrong-rows.md: k is any real number.
            (
                "(-2*c*sqrt(t)/(sqrt(pi)*a) +\n"
                "         c**(S(3)/2)*exp(a*t/c)*erf(sqrt(a)*sqrt(t)/sqrt(c))/a**(S(3)/2)) *\n"
                "        Heaviside(t)/(c*sqrt(k)))",
                "InverseLaplaceTransform(1/sqrt(k*s)/(c*s-a)/s, s, t, None))",
            ),
            (
                "(sqrt(a)*sqrt(b)*exp(b*t)*erfc(sqrt(b)*sqrt(t)) +",
                "(sqrt(a)*sqrt(b)*exp(b*t)*erf(sqrt(b)*sqrt(t)) +",
            ),
            (
                "             (-2*a*t + 1)*(erf(sqrt(a)*sqrt(t)) -\n"
                "                           1)*exp(a*t) + 1)*Heaviside(t))",
                "             (2*a*t + 1)*exp(a*t)*erfc(sqrt(a)*sqrt(t)))*Heaviside(t))",
            ),
            (
                "            3*(-2*a**3*t**(S(5)/2)*(2*a**2*t + 5)/(3*sqrt(pi)) +\n"
                "               t*(4*a**4*t**2 + 12*a**2*t + 3)*exp(a**2*t) *\n"
                "               erfc(a*sqrt(t))/3)*Heaviside(t))",
                "            (-2*a*t**(S(3)/2)*(2*a**2*t + 5)/sqrt(pi) +\n"
                "             t*(4*a**4*t**2 + 12*a**2*t + 3)*exp(a**2*t) *\n"
                "             erfc(a*sqrt(t)))*Heaviside(t))",
            ),
            (
                "assert ILTF(k*F(s-a)) == k*f(t)*exp(-a*t)",
                "assert ILTF(k*F(s-a)) == k*f(t)*exp(a*t)",
            ),
        ],
    },
    "functions/elementary/tests/test_hyperbolic.py": {
        # asinh-rewrite-to-atanh-changes-the-imaginary-cut.md
        "test_asinh_rewrite": [
            (
                "assert asinh(x).rewrite(atanh) == atanh(x/sqrt(1 + x**2))",
                "assert asinh(x).rewrite(atanh) == 2*atanh(x/(1 + sqrt(1 + x**2)))",
            ),
        ],
        "test_derivs": [
            (
                "assert asech(x).diff(x) == " + ASECH_OLD,
                "assert asech(x).diff(x) == " + ASECH_NEW,
            )
        ],
        # PR #30590: retain the branch-point value, not global oddness.
        "test_acoth": [
            (
                "assert acoth(-x) == -acoth(x)",
                "assert acoth(-x) == acoth(-x, evaluate=False)",
            )
        ],
        "test_asech_nseries": [
            (
                "assert asech(I*x - 3)._eval_nseries(x, 4, None) == -asech(-3) - sqrt(2)*x/12 - \\\n    17*sqrt(2)*I*x**2/576 + 443*sqrt(2)*x**3/41472 + O(x**4)",
                "assert asech(I*x - 3)._eval_nseries(x, 4, None) == -asech(-3) + sqrt(2)*x/12 + \\\n    17*sqrt(2)*I*x**2/576 - 443*sqrt(2)*x**3/41472 + O(x**4)",
            ),
            (
                "assert asech(-I*x - 3)._eval_nseries(x, 4, None) == asech(-3) - sqrt(2)*x/12 + \\\n    17*sqrt(2)*I*x**2/576 + 443*sqrt(2)*x**3/41472 + O(x**4)",
                "assert asech(-I*x - 3)._eval_nseries(x, 4, None) == asech(-3) + sqrt(2)*x/12 - \\\n    17*sqrt(2)*I*x**2/576 - 443*sqrt(2)*x**3/41472 + O(x**4)",
            ),
        ],
    },
    # PR #30523: a zero base with unknown exponent sign may be a pole.
    "core/tests/test_assumptions.py": {
        "test_Pow_is_algebraic": [
            (
                "assert Pow(0, e, evaluate=False).is_algebraic\n",
                "assert Pow(0, e, evaluate=False).is_algebraic is None\n",
            )
        ]
    },
    "functions/elementary/tests/test_trigonometric.py": {
        # #28361: keep the original atan(zoo) call, change ONLY its RHS.
        "test_atan": [
            (
                "assert atan(zoo) == AccumBounds(-pi/2, pi/2)",
                "assert atan(zoo) == atan(zoo, evaluate=False)",
            )
        ],
        "test_evenodd_rewrite": [
            (
                "assert _check_odd_rewrite(func, expr)",
                "assert (_check_no_rewrite(func, expr) if func is acot and S(expr).is_nonzero is not True else _check_odd_rewrite(func, expr))",
            ),
            (
                "assert func(\n            x - y) == -func(y - x)  # it doesn't matter which form is canonical",
                "assert ((_check_no_rewrite(func, x - y) and _check_no_rewrite(func, y - x)) if func is acot else func(x - y) == -func(y - x))",
            ),
        ],
    },
    # PR #30353, commits 96198e27a916, 7e94f2440403, 5e24e3954226.
    "functions/special/tests/test_error_functions.py": {
        # docs/known-differences/ei-to-li-rewrite-can-change-logarithm-sheet.md
        "test_ei": [
            (
                "assert Ei(2*log(x)).rewrite(li) == li(x**2)",
                "assert (Ei(2*log(x)).rewrite(li).subs(x, -2) == Ei(2*log(-2)) and Ei(2*log(x)).rewrite(li).subs(x, 2) == li(4))",
            ),
        ],
        "test_erfi": [
            (
                "assert erfi(z).rewrite('expint') == sqrt(-z**2)/z - z*expint(S.Half, -z**2)/sqrt(S.Pi)",
                "assert erfi(z).rewrite('expint') == -sqrt(-z**2)/z - z*expint(S.Half, -z**2)/sqrt(S.Pi)",
            )
        ],
        "test_li": [
            (
                "assert li(z).rewrite(Shi) == (-log(1/log(z))/2 + log(log(z))/2 +\n                                  Chi(log(z)) - Shi(log(z)))",
                "assert li(z).rewrite(Shi) == (-log(1/log(z))/2 - log(log(z))/2 +\n                                  Chi(log(z)) + Shi(log(z)))",
            ),
            (
                "assert li(z).rewrite(Chi) == (-log(1/log(z))/2 + log(log(z))/2 +\n                                  Chi(log(z)) - Shi(log(z)))",
                "assert li(z).rewrite(Chi) == (-log(1/log(z))/2 - log(log(z))/2 +\n                                  Chi(log(z)) + Shi(log(z)))",
            ),
        ],
    },
    # PRs #28714/#28773: preserve each assertion and its original input,
    # but require EmptySet or the reviewed exception, not an invalid point.
    # docs/known-differences/periodic-inequalities-are-cut-to-one-period.md: over
    # the reals the solution is the union of all translates of one period.
    "solvers/tests/test_inequalities.py": {
        "test_trig_inequalities": [
            (
                "assert isolve(sin(x) < S.Half, x, relational=False) == \\\n        Union(Interval(0, pi/6, False, True), Interval.open(pi*Rational(5, 6), 2*pi))",
                "assert isolve(sin(x) < S.Half, x, relational=False).base_set.args == (\n        Union(Interval(0, pi/6, False, True), Interval.open(pi*Rational(5, 6), 2*pi)), S.Integers)",
            ),
            (
                "assert isolve(sin(x) > S.Half, x, relational=False) == \\\n        Interval(pi/6, pi*Rational(5, 6), True, True)",
                "assert isolve(sin(x) > S.Half, x, relational=False).base_set.args == (\n        Interval(pi/6, pi*Rational(5, 6), True, True), S.Integers)",
            ),
            (
                "assert isolve(cos(x) < S.Zero, x, relational=False) == \\\n        Interval(pi/2, pi*Rational(3, 2), True, True)",
                "assert isolve(cos(x) < S.Zero, x, relational=False).base_set.args == (\n        Interval(pi/2, pi*Rational(3, 2), True, True), S.Integers)",
            ),
            (
                "assert isolve(cos(x) >= S.Zero, x, relational=False) == \\\n        Union(Interval(0, pi/2), Interval.Ropen(pi*Rational(3, 2), 2*pi))",
                "assert isolve(cos(x) >= S.Zero, x, relational=False).base_set.args == (\n        Union(Interval(0, pi/2), Interval.Ropen(pi*Rational(3, 2), 2*pi)), S.Integers)",
            ),
            (
                "assert isolve(tan(x) < S.One, x, relational=False) == \\\n        Union(Interval.Ropen(0, pi/4), Interval.open(pi/2, pi))",
                "assert isolve(tan(x) < S.One, x, relational=False).base_set.args == (\n        Union(Interval.Ropen(0, pi/4), Interval.open(pi/2, pi)), S.Integers)",
            ),
            (
                "assert isolve(sin(x) <= S.Zero, x, relational=False) == \\\n        Union(FiniteSet(S.Zero), Interval.Ropen(pi, 2*pi))",
                "assert isolve(sin(x) <= S.Zero, x, relational=False).base_set.args == (\n        Union(FiniteSet(S.Zero), Interval.Ropen(pi, 2*pi)), S.Integers)",
            ),
        ],
    },
    "solvers/tests/test_solveset.py": {
        # solveset-discards-a-vanishing-product-coefficient.md: the zeros of
        # a parameter multiplying the unknown keep their own solutions.
        "test_solve_mul": [
            (
                "Union({log(3)}, Intersection({-b/a}, S.Reals))",
                "Union({log(3)}, ConditionSet(x, Eq(a*x + b, 0), S.Reals))",
            ),
        ],
        # Specialize the original equation: both constant fibers exclude the
        # original reciprocal pole. Also check an isolated root and no root.
        "test_solve_invert": [
            (
                "assert solveset_real(y - b*exp(a/x), x) == Intersection(\n"
                "        S.Reals, FiniteSet(a/log(y/b)))",
                "answer = solveset_real(y - b*exp(a/x), x)\n"
                "    assert [answer.subs({a: A, b: B, y: Y}, simultaneous=True) for A, B, Y in "
                "((0, 1, 1), (1, 0, 0), (1, 1, E), (1, 0, 1))] == "
                "[S.Reals - FiniteSet(0), S.Reals - FiniteSet(0), FiniteSet(1), S.EmptySet]",
            ),
        ],
        "test_solve_polynomial_symbolic_param": [
            (
                "        FiniteSet((b/y - 1)/a) - FiniteSet(-1/a)",
                "        Union(ConditionSet(x, Eq(a, 0) & Eq(-b + y, 0), S.Complexes), ConditionSet(x, Ne(a, 0) & Ne(y, 0), FiniteSet((b/y - 1)/a) - FiniteSet(-1/a)))",
            ),
            (
                "        FiniteSet(-a*y/(y - b)) - FiniteSet(-a)",
                "        ConditionSet(x, Ne(y - b, 0), FiniteSet(-a*y/(y - b)) - FiniteSet(-a))",
            ),
        ],
        # The original roots for a != 0, and the root -c/b or the constant
        # equation c = 0 for a = 0.
        "test_solveset_complex_polynomial": [
            (
                "assert solveset_complex(a*x**2 + b*x + c, x) == \\\n        FiniteSet(",
                "assert solveset_complex(a*x**2 + b*x + c, x) == Union(ConditionSet(x, Eq(a, 0) & Eq(b, 0) & Eq(c, 0), S.Complexes), \\\n"
                "        ConditionSet(x, Eq(a, 0) & Ne(b, 0), FiniteSet(-c/b)), ConditionSet(x, Ne(a, 0), FiniteSet(",
            ),
            (
                "-b/(2*a) + sqrt(-4*a*c + b**2)/(2*a))\n",
                "-b/(2*a) + sqrt(-4*a*c + b**2)/(2*a))))\n",
            ),
        ],
        # The root 1/a**2 needs sqrt(1/a**2) = 1/a.
        "test_solve_complex_sqrt": [
            (
                "        FiniteSet(S.Zero, 1 / a ** 2)",
                "        Union(FiniteSet(S.Zero), ConditionSet(x, Ne(a, 0) & Eq(sqrt(x) - 1/a, 0), FiniteSet(1 / a ** 2)))",
            ),
        ],
        "test_solve_trig_hyp_symbolic": [
            (
                "solveset(sin(a*x), x), ConditionSet(x, Ne(a, 0), Union(",
                "solveset(sin(a*x), x), Union(ConditionSet(x, Eq(a, 0), S.Complexes), ConditionSet(x, Ne(a, 0), Union(",
            ),
            (
                "ImageSet(Lambda(n, 2*n*pi/a), S.Integers))))",
                "ImageSet(Lambda(n, 2*n*pi/a), S.Integers)))))",
            ),
        ],
        "test_issue_13396": [
            (
                "sol = FiniteSet(0)",
                "sol = Union(FiniteSet(0), ConditionSet(y, Eq(-2*Abs(x), 0), S.Reals))",
            ),
        ],
        "test_issue_11174": [
            (
                "soln = Intersection(S.Reals, FiniteSet(s))",
                "soln = Union("
                "ConditionSet(x, Eq(tan(t), 0) & Eq(sqrt(r)*Abs(tan(t))/sqrt(tan(t)**2 + 1), 0), S.Reals), "
                "ConditionSet(x, Ne(tan(t), 0), Intersection(S.Reals, FiniteSet(s))))",
            ),
        ],
        "test_multi_exp": [
            (
                "solveset((d*exp(exp(a*x + b)) + c), x),\\\n        imageset(",
                "solveset((d*exp(exp(a*x + b)) + c), x),\\\n        Union("
                "ConditionSet(x, Eq(a, 0) & Eq(c + d*exp(exp(b)), 0), S.Complexes), "
                "ConditionSet(x, Eq(c, 0) & Eq(d, 0), S.Complexes), ConditionSet(x, Ne(a, 0) & Ne(d, 0), imageset(",
            ),
            (
                "ProductSet(S.Integers, S.Integers))))\n\n",
                "ProductSet(S.Integers, S.Integers))))))\n\n",
            ),
            # The same three parts; the last is the original set for a, d != 0.
            (
                "solveset((d*exp(exp(exp(a*x + b))) + c), x),",
                "solveset((d*exp(exp(exp(a*x + b))) + c), x).args[2].base_set,",
            ),
            (
                "solveset((d*exp(exp(exp(exp(a*x + b)))) + c), x),",
                "solveset((d*exp(exp(exp(exp(a*x + b)))) + c), x).args[2].base_set,",
            ),
        ],
        # solveset-complex-log-ignores-the-principal-strip.md: log(x) = y needs
        # -pi < im(y) <= pi; keep the input, check both sides of the strip.
        "test_invert_complex": [
            (
                "assert invert_complex(log(x), y, x) == (x, FiniteSet(exp(y)))",
                "assert [invert_complex(log(x), y, x)[1].subs(y, v) for v in (1, 2*pi*I)] == [FiniteSet(S.Exp1), S.EmptySet]",
            )
        ],
        # affine-solve-divides-by-a-vanishing-parameter.md
        "test_solve_polynomial": [
            (
                "assert solveset_real(3*x - 2, x) == FiniteSet(Rational(2, 3))",
                "assert FiniteSet(Rational(2, 3)) == solveset_real(3*x - 2, x)\n"
                "    coeff = Symbol('audit18_coeff')\n"
                "    assert solveset(coeff*x - 1, x) == ConditionSet(x, Eq(coeff*x - 1, 0), S.Complexes)\n"
                "    assert solveset(coeff*x, x) == ConditionSet(x, Eq(coeff*x, 0), S.Complexes)\n"
                "    rhs = Symbol('audit19_rhs')\n"
                "    guarded = solveset(coeff*x-rhs, x)\n"
                "    assert [guarded.subs(coeff, a).subs(rhs, b) for a, b in ((0,0), (0,1), (2,1))] == [S.Complexes, S.EmptySet, FiniteSet(Rational(1,2))]",
            ),
        ],
        # solveset-principal-branch-candidates.md: the lower candidate
        # contributes 2*pi*I when substituted into the original logs.
        "test_logarithmic": [
            (
                "assert solveset_real(log(x - 3) + log(x + 3), x) == FiniteSet(\n"
                "        -sqrt(10), sqrt(10))",
                "assert solveset_real(log(x - 3) + log(x + 3), x) == FiniteSet(sqrt(10))",
            ),
            # At z = 2*I*pi no candidate is a root.
            (
                "        Intersection(S.Reals, FiniteSet(-sqrt(y**2 - y*exp(z)),\n            sqrt(y**2 - y*exp(z)))) - \\\n",
                "        ConditionSet(x, Eq(eq, 0), Intersection(S.Reals, FiniteSet(-sqrt(y**2 - y*exp(z)),\n            sqrt(y**2 - y*exp(z))))) - \\\n",
            ),
            # At y = 2, x = -1 the equation is -2*I*pi = 0.
            (
                "assert solveset(log(x**y) - y*log(x), x, S.Reals) == S.Reals",
                "assert solveset(log(x**y) - y*log(x), x, S.Reals) == ConditionSet(x, Eq(log(x**y) - y*log(x), 0), S.Reals)",
            ),
        ],
        "test_solve_logarithm": [
            (
                "assert _solve_logarithm(log(x**y) - y*log(x), 0, x, S.Reals) == S.Reals",
                "assert _solve_logarithm(log(x**y) - y*log(x), 0, x, S.Reals) == ConditionSet(x, Eq(log(x**y) - y*log(x), 0), S.Reals)",
            ),
        ],
        # Already adopted #30589 cancellation safety keeps this Eq held for
        # generic x. Require its exact linear coefficients on the SAME input,
        # rather than the error caused by 1.14's premature Boolean False.
        "test_linear_eq_to_matrix": [
            (
                "raises(ValueError, lambda: linear_eq_to_matrix(Eq(x, x + 1), x))",
                "assert linear_eq_to_matrix(Eq(x, x + 1), x) == (Matrix([[0]]), Matrix([[1]]))",
            )
        ],
        # PR #30781: same original subs inputs; exact forms instead of the
        # former approximate all_close check after forced bound renaming.
        "test_old_trig_issues": [
            (
                "# replace Dummy n by the regular Symbol n to allow all_close comparison.\n    ret = ret.subs(ret.atoms(Dummy).pop(), n)\n    assert all_close(ret, sol)",
                "# PR #30781 protects the bound Dummy; pin the exact master form.\n    ret = ret.subs(ret.atoms(Dummy).pop(), n)\n    assert str(ret) == 'Union(ImageSet(Lambda(_n, _n*pi - 0.523598775598299), Integers), ImageSet(Lambda(_n, _n*pi + 0.523598775598299), Integers))'",
            ),
            (
                "ret = solveset(cos(2*x) - 0.5, x, S.Complexes)\n    ret = ret.subs(ret.atoms(Dummy).pop(), n)\n    assert all_close(ret, sol)",
                "ret = solveset(cos(2*x) - 0.5, x, S.Complexes)\n    ret = ret.subs(ret.atoms(Dummy).pop(), n)\n    assert str(ret) == 'Union(ImageSet(Lambda(_n, _n*pi - 0.523598775598299), Integers), ImageSet(Lambda(_n, _n*pi + 0.523598775598299), Integers))'",
            ),
        ],
        "test_nonlinsolve_basic": [
            (
                "assert nonlinsolve(system, [y]) == S.EmptySet",
                "assert [(answer.subs(x, 0).contains(Tuple(5)), answer.subs(x, 0).contains(Tuple(6)), "
                "answer.subs(x, 1)) for answer in (nonlinsolve(system, [y]),)] == "
                "[(S.true, S.false, S.EmptySet)]",
            ),
            *[
                (
                    f"assert nonlinsolve([x**2 -1], {target}) == FiniteSet((S.EmptySet,))",
                    f"assert nonlinsolve([x**2 -1], {target}) == {expected}",
                )
                for target, expected in (
                    ("[sin(x)]", "FiniteSet((-sin(1),), (sin(1),))"),
                    ("sin(x)", "FiniteSet((-sin(1),), (sin(1),))"),
                    ("x + y", "FiniteSet((y - 1,), (y + 1,))"),
                )
            ],
        ],
        "test_substitution_with_infeasible_solution": [
            (
                "assert sol != nonlinsolve(system, solvefor)",
                "answer = nonlinsolve(system, solvefor)\n"
                "    zeros = {p: 0 for p in (a00, a01, a10, a11, m2, m4, m5, m6, m7)}\n"
                "    fiber = answer.subs(zeros)\n"
                "    origin = Tuple(*([0] * len(solvefor)))\n"
                "    off_system = Tuple(*[int(v == m0) for v in solvefor])\n"
                "    blocked = [answer.subs(zeros | {p: 1}) for p in (m2, m4, m5, m6, m7)]\n"
                "    assert (fiber.contains(origin), fiber.contains(off_system), blocked) == "
                "(S.true, S.false, [S.EmptySet] * 5)",
            ),
        ],
        "test_issue_19144": [
            (
                "assert nonlinsolve([Eq(x + 1/x, 1/x)], [x]) == FiniteSet((S.EmptySet,))",
                "assert nonlinsolve([Eq(x + 1/x, 1/x)], [x]) == S.EmptySet",
            )
        ],
        "test_issue_5132_2": [
            (
                "s_x = sqrt(r/(tan(t)**2 + 1))\n    s_y = sqrt(r/(tan(t)**2 + 1))*tan(t)\n    soln = FiniteSet((s_x, s_y), (-s_x, -s_y))\n    assert nonlinsolve(system, [x, y]) == soln",
                "from sympy.simplify import trigsimp\n    s_x = sqrt(r*cos(t)**2)\n    s_y = s_x*tan(t)\n    soln = Union(*(ConditionSet(Tuple(x, y), Eq(x, sign*s_x) & Eq(y, sign*s_y) & Ne(sign*s_x, 0), S.Reals**2) for sign in (-1, 1)))\n    assert trigsimp(nonlinsolve(system, [x, y])) == soln",
            )
        ],
        # nonlinsolve-drops-equations-it-cannot-solve.md (through
        # test_substitution_incorrect): an equation without a solution empties
        # the system, and an unsolved one stays in the answer as a condition.
        "test_nonlinsolve_complex": [
            (
                "(ImageSet(Lambda(n, I*(2*n*pi + arg(sin(2*n*I*pi - log(3))))\n                         + log(Abs(sin(2*n*I*pi - log(3))))), S.Integers),",
                "(ImageSet(Lambda(((n, k),), I*(2*k*pi + arg(sin(2*n*I*pi - log(3))))\n                         + log(sqrt(-sin(2*n*I*pi - log(3))*sin(2*n*I*pi + log(3))))), ProductSet(S.Integers, S.Integers)),",
            ),
            ("n = Dummy('n')", "n, k = Dummy('n'), Dummy('k')"),
        ],
        "test_issue_13961": [
            (
                "Complement({q}, {0})),\n                    (lx + mx/q, (cx*q - jx*q - nx)/q**2*-1, cx, mx/q**2, jx, lx, mx, nx, Complement({q}, {0})))",
                "Complement({q}, {0})))\n",
            )
        ],
        "test_issue_17566": [
            (
                "FiniteSet((-log(81)/log(3), 1))",
                "Union(FiniteSet((-log(81)/log(3), 1)), ConditionSet(Tuple(x, y), Eq(27*3**x*3**y - 1, 0) & Eq(32*2**x*2**y - 4**y, 0), S.Complexes**2))",
            )
        ],
        "test_issue_19587": [
            (
                "FiniteSet((-log(81)/log(3), 1))",
                "Union(FiniteSet((-log(81)/log(3), 1)), ConditionSet(Tuple(m, n), Eq(27*3**m*3**n - 1, 0) & Eq(32*2**m*2**n - 4**n, 0), S.Complexes**2))",
            )
        ],
        "test_issue_14565": [
            (
                "FiniteSet((-n*I, ImageSet(Lambda(n, n*I), S.Integers)))",
                "FiniteSet((ImageSet(Lambda(n, -n*I), S.Integers), ImageSet(Lambda(n, n*I), S.Integers)))",
            )
        ],
        "test_issue_17566_actual": [
            (
                "FiniteSet((log(3 - 2**y)/log(2), y))",
                "ConditionSet(Tuple(x, y), Eq(2**x + 2**y - 3, 0) & Eq(4**x + 9**y - 5, 0), S.Complexes**2)",
            )
        ],
        "test_issue_22413": [
            (
                "# First solution is not correct, but the issue was an exception\n    sols = FiniteSet((x, S.Zero), (-exp(y) - S.Half, y))",
                "# One unknown is isolated, the other equation is not solved\n    second = Eq(4*x*exp(2*x) + 4*y*exp(2*x + y) + 4*exp(2*x + y) + 1, 0)\n    sols = Union(*(ConditionSet(Tuple(x, y), first & second, S.Complexes**2) for first in (Eq(y, 0), Eq(x, -exp(y) - S.Half))))",
            )
        ],
        "test_issue_19814": [
            (
                "FiniteSet((log(2**(2*n))/log(2), S.Complexes))",
                "ConditionSet(Tuple(m, n), Eq(2**m - 2**(2*n), 0) & Eq(4*2**m - 2**(4*n), 0), S.Complexes**2)",
            )
        ],
        "test_issue_21890": [
            (
                "assert nonlinsolve([4*x**3*y**4 - 2*y, 4*x**4*y**3 - 2*x], x, y) == {\n",
                "assert nonlinsolve([4*x**3*y**4 - 2*y, 4*x**4*y**3 - 2*x], x, y) == {(0, 0),\n",
            ),
            (
                "ans = {(2**(S(2)/3)/(2*ry), ry),",
                "ans = {(0, 0), (2**(S(2)/3)/(2*ry), ry),",
            ),
        ],
        "test_substitution_redundant": [
            ("assert len(res) == 5", "assert len(res) == 3  # each solution once"),
        ],
        "test_substitution_incorrect": [
            ("[h, k, f]) == {(1, 1, f)}", "[h, k, f]) == S.EmptySet"),
            (
                "[x, y, z]) == \\\n                        {(-y - z, y, z)}",
                "[x, y, z]) == \\\n                        S.EmptySet",
            ),
            ("{(d, -d, -d, d)}", "{(-I, I, I, -I), (I, -I, -I, I)}"),
            ("{(0, b)}\n", "{(0, b), (log(2), 2)}\n"),
            ("free_symbols == {z}", "free_symbols == set()"),
        ],
        "test_nonlinsolve_abs": [
            (
                "assert nonlinsolve([Abs(x) - y], x, y) == soln",
                'assert str(raises(NotImplementedError, lambda: nonlinsolve([Abs(x) - y], x, y)).value) == "nonlinsolve cannot solve equations with Abs in the complex domain"',
            )
        ],
    },
}

DOCUMENTATION_EDITS = {
    "sympy.ntheory.elliptic_curve.EllipticCurve.order": [
        (">>> e2.order\n19", ">>> e2.order\n20", 1)
    ],
    CHEBYSHEVT_HOME: [
        (f">>> {source}{old}", f">>> {source}{new}", 1)
        for source, old, new in CHEBYSHEVT_EDITS
    ],
    "sympy.printing.mathematica.mathematica_code": [
        ("'(1/120)*x^5 - 1/6*x^3 + x'", "'(1/120)*x^5 - (1/6)*x^3 + x'", 1),
    ],
    WIGNER9J_HOME: [
        (WIGNER9J_OLD, WIGNER9J_NEW, 1),
        (
            "``None``. Providing a precision can\n    drastically speed up the calculation.",
            "``None`` (or zero) keeps the result exact. A positive precision\n    requests decimal digits; the recoupling sum is evaluated exactly\n    before the final numerical evaluation.",
            1,
        ),
        ("value of the 3j symbol exactly.", "value of the 9j symbol exactly.", 1),
    ],
    CNF_HOME: [(CNF_OLD, CNF_NEW, 1)],
    RICCATI_HOME: [(RICCATI_OLD, RICCATI_NEW, 1)],
    PCGS_HOME: [(PCGS_DOC_OLD, PCGS_DOC_NEW, 1)],
    QUAT_EXP_HOME: [(QUAT_EXP_OLD, QUAT_EXP_NEW, 1)],
    PUISEUX_HOME: [(PUISEUX_ROOT_OLD + "\n", PUISEUX_ROOT_NEW + "\n", 1)],
    EXCENTERS_HOME: [(EXCENTERS_OLD, EXCENTERS_NEW, 1)],
    KRONECKER_HOME: [(KRONECKER_OLD, KRONECKER_NEW, 1)],
    ODE_HOME: [(ODE_OLD, ODE_NEW, 1)],
    FUNCTION_RANGE_HOME: [
        (
            ">>> function_range(tan(x), x, Interval(-pi/2, pi/2))\nInterval(-oo, oo)\n",
            ">>> function_range(tan(x), x, Interval(-pi/2, pi/2))\nReals\n",
            1,
        ),
        (
            ">>> function_range(log(x), x, S.Reals)\nInterval(-oo, oo)\n",
            ">>> function_range(log(x), x, S.Reals)\nReals\n",
            1,
        ),
    ],
    PERMUTATION_HOME: [
        (
            ">>> Permutation(1, 2)(3)\nTraceback (most recent call last):\n...\nIndexError: list index out of range\n",
            ">>> Permutation(1, 2)(3)\nTraceback (most recent call last):\n...\nTypeError: 3 should be an integer between 0 and 2\n",
            1,
        )
    ],
    "sympy.solvers.solveset.nonlinsolve": [
        (
            "A :class:`~.FiniteSet` of ordered tuple of values of `symbols` for which the `system`\nhas solution. Order of values in the tuple is same as symbols present in\nthe parameter `symbols`.\n\nPlease note that general :class:`~.FiniteSet` is unordered, the solution\nreturned here is not simply a :class:`~.FiniteSet` of solutions, rather it\nis a :class:`~.FiniteSet` of ordered tuple, i.e. the first and only\nargument to :class:`~.FiniteSet` is a tuple of solutions, which is\nordered, and, hence ,the returned solution is ordered.\n\nAlso note that solution could also have been returned as an ordered tuple,\nFiniteSet is just a wrapper ``{}`` around the tuple. It has no other\nsignificance except for the fact it is just used to maintain a consistent\noutput format throughout the solveset.",
            "A :class:`~.Set` representing the ordered values of `symbols` for which\nthe `system` has a solution. Results are typically returned as a\n:class:`~.FiniteSet` of ordered tuples. Unresolved denominator restrictions\nmay require a :class:`~.ConditionSet`, and multiple set-valued branches\nmay form a :class:`~.Union`.\n\nA :class:`~.FiniteSet` is unordered, but the values in each solution tuple\nfollow the order of the parameter `symbols`.",
            1,
        )
    ],
    ASECH_HOME: [(ASECH_OLD, ASECH_NEW, 1)],
    LI_HOME: [(LI_OLD, LI_NEW, 2)],
}
DOCTEST_EDITS = {
    **INEQUALITY_DISPLAY_EDITS,
    # elliptic-curve-orders-and-torsion.md
    "sympy.ntheory.elliptic_curve.EllipticCurve.order": [
        ("e2.order\n", "19\n", "20\n")
    ],
    # convergence-tests-ignore-lattice-poles-and-misclassify-products.md
    "sympy.concrete.products.Product.is_convergent": [
        ("Product(cos(pi/n), (n, 1, oo)).is_convergent()\n", "True\n", "False\n")
    ],
    # rayleigh-and-reciprocal-cdfs-escape-the-support.md
    "sympy.stats.crv_types.Reciprocal": [
        (
            "cdf(R)(x)\n",
            "Piecewise((log(a)/(log(a) - log(b)) - log(x)/(log(a) - log(b)), a <= x), (0, True))\n",
            "Piecewise((0, x <= a), (log(a)/(log(a) - log(b)) - log(x)/(log(a) - log(b)), x < b), (1, True))\n",
        )
    ],
    CHEBYSHEVT_HOME: CHEBYSHEVT_EDITS,
    "sympy.solvers.ode.ode.ode_2nd_power_series_ordinary": [
        (
            "pprint(dsolve(eq, hint='2nd_power_series_ordinary'))\n",
            (
                "          / 4    2    \\        /     2\\\n"
                "          |x    x     |        |    x |    / 6\\\n"
                "f(x) = C2*|-- - -- + 1| + C1*x*|1 - --| + O\\x /\n"
                "          \\24   2     /        \\    6 /\n"
            ),
            (
                "                  3       5            2       4        \n"
                "              C2*x    C2*x         C1*x    C1*x     / 6\\\n"
                "f(x) = C2*x - ----- + ----- + C1 - ----- + ----- + O\\x /\n"
                "                6      120           2      24          \n"
            ),
        ),
    ],
    # docs/known-differences/beta-density-and-cdf-escape-the-support.md
    "sympy.stats.crv_types.Beta": [
        (
            "pprint(D, use_unicode=False)\n",
            " alpha - 1        beta - 1\nz         *(1 - z)\n--------------------------\n      B(alpha, beta)\n",
            "/            0               for z < 0 \n|                                      \n| alpha - 1        beta - 1            \n|z         *(1 - z)                    \n<--------------------------  for z <= 1\n|      B(alpha, beta)                  \n|                                      \n|            0               otherwise \n\\                                      \n",
        ),
    ],
    "sympy.printing.mathematica.mathematica_code": [
        (
            "mcode(sin(x).series(x).removeO())\n",
            "'(1/120)*x^5 - 1/6*x^3 + x'\n",
            "'(1/120)*x^5 - (1/6)*x^3 + x'\n",
        ),
    ],
    WIGNER9J_HOME: [
        (
            "wigner_9j(1,1,1, 1,1,1, 1,1,0, prec=64)\n",
            WIGNER9J_OLD + "\n",
            WIGNER9J_NEW + "\n",
        )
    ],
    CNF_HOME: [("cnf.clauses\n", CNF_OLD + "\n", CNF_NEW + "\n")],
    RICCATI_HOME: [("sol\n", RICCATI_OLD + "\n", RICCATI_NEW + "\n")],
    PCGS_HOME: [(PCGS_SOURCE, "[3]\n", "[3, 3]\n")],
    QUAT_EXP_HOME: [("q.exp()\n", QUAT_EXP_OLD + "\n", QUAT_EXP_NEW + "\n")],
    PUISEUX_HOME: [
        (
            "rs_nth_root(8*x + x**2 + x**3, 3, x, 5)\n",
            PUISEUX_ROOT_OLD + "\n",
            PUISEUX_ROOT_NEW + "\n",
        )
    ],
    # normal-lines-of-ellipses-can-miss-the-point.md: two more normals.
    "sympy.geometry.ellipse.Ellipse.normal_lines": [
        (
            "e.normal_lines(c + Point(1, 0))\n",
            "[Line2D(Point2D(0, 0), Point2D(1, 0))]\n",
            "[Line2D(Point2D(0, 0), Point2D(1, 0)), "
            "Line2D(Point2D(1, 0), Point2D(2, sqrt(21)/3)), "
            "Line2D(Point2D(1, 0), Point2D(2, -sqrt(21)/3))]\n",
        ),
        # The second line goes through (3, 3), not (3, -3).
        (
            "e.normal_lines((3, 3), prec=2)\n",
            "[Line2D(Point2D(-0.81, -2.7), Point2D(0.19, -1.2)),\n"
            "Line2D(Point2D(1.5, -2.0), Point2D(2.5, -2.7))]\n",
            "[Line2D(Point2D(-0.81, -2.7), Point2D(0.19, -1.2)), "
            "Line2D(Point2D(1.5, 2.0), Point2D(2.5, 2.7))]\n",
        ),
    ],
    EXCENTERS_HOME: [
        ("t.excenters[t.sides[0]]\n", EXCENTERS_OLD + "\n", EXCENTERS_NEW + "\n")
    ],
    KRONECKER_HOME: [
        (
            "combine_kronecker(KroneckerProduct(A, B)+KroneckerProduct(B.T, A.T))\n",
            KRONECKER_OLD + "\n",
            KRONECKER_NEW + "\n",
        )
    ],
    ODE_HOME: [
        (
            "classify_ode(f(x).diff(x, 2) + 3*f(x).diff(x) + 2*f(x) - 4)\n",
            ODE_OLD + "\n",
            ODE_NEW + "\n",
        )
    ],
    ASECH_HOME: [("asech(x).diff(x)\n", ASECH_OLD + "\n", ASECH_NEW + "\n")],
    FUNCTION_RANGE_HOME: [
        (source, FUNCTION_RANGE_OLD, FUNCTION_RANGE_NEW)
        for source in FUNCTION_RANGE_SOURCES
    ],
    PERMUTATION_HOME: [(PERMUTATION_SOURCE, PERMUTATION_OLD, PERMUTATION_NEW)],
    LI_HOME: [
        (f"li(z).rewrite({target})\n", LI_OLD + "\n", LI_NEW + "\n")
        for target in ("Shi", "Chi")
    ],
}


def replace_expected(text, before, after, context, count=1):
    if text.count(before) != count:
        raise ValueError(f"Unreviewed upstream expectation drift: {context}")
    return text.replace(before, after, count)


def test_source(path, source):
    """Replace only reviewed expectations inside their named test functions."""
    functions = TEST_EDITS.get(path)
    if not functions:
        return source
    try:
        tree = ast.parse(source)
    except SyntaxError as error:
        raise ValueError(f"Unreviewed upstream expectation drift: {path}") from error
    lines = source.splitlines(keepends=True)
    patches = []
    for name, edits in functions.items():
        # "test_f" names a module-level test, "TestC::test_m" a class's
        # method. The span includes the decorators (parametrized cases).
        *owners, leaf = name.split("::")
        body = tree.body
        for owner in owners:
            classes = [
                n for n in body if isinstance(n, ast.ClassDef) and n.name == owner
            ]
            body = classes[0].body if len(classes) == 1 else []
        nodes = [
            node
            for node in body
            if isinstance(node, ast.FunctionDef) and node.name == leaf
        ]
        if len(nodes) != 1:
            raise ValueError(f"Unreviewed upstream test drift: {path}::{name}")
        node = nodes[0]
        start = min([d.lineno for d in node.decorator_list] + [node.lineno]) - 1
        end = node.end_lineno
        old = "".join(lines[start:end])
        new = old
        # An edit is (before, after) or (before, after, occurrences).
        for before, after, *count in edits:
            new = replace_expected(new, before, after, f"{path}::{name}", *count)
        # Preserve assertion coverage except for individually reviewed
        # replacements that explicitly add checks.
        old_count = sum(
            isinstance(n, ast.Assert) for n in ast.walk(ast.parse(dedent(old)))
        )
        new_count = sum(
            isinstance(n, ast.Assert) for n in ast.walk(ast.parse(dedent(new)))
        )
        if old_count + ADDED_ASSERTIONS.get((path, name), 0) != new_count:
            raise ValueError(f"Adoption changed assertion count: {path}::{name}")
        patches.append((start, end, new))
    # Replace independent spans from the bottom up. Earlier
    # offsets still refer to the original file when a patch changes length.
    for start, end, new in sorted(patches, reverse=True):
        lines[start:end] = [new]
    return "".join(lines)


def documentation(home, text):
    """The same reviewed correction in the generated public documentation."""
    for before, after, count in DOCUMENTATION_EDITS.get(home, []):
        text = replace_expected(text, before, after, home, count)
    return public_help(text)


# The four ordering classes share the same walkthrough. Only order chains
# can carry a symbolic prefix; mixed structural comparisons fail closed.
_CHAIN_DOCTESTS = {
    f"sympy.core.relational.{cls}"
    for cls in ("GreaterThan", "LessThan", "StrictGreaterThan", "StrictLessThan")
}
_CHAIN_WANTS = [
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
]


def doctest_expectations(test):
    """Change only the adopted example's expected output, not its source."""
    edits = DOCTEST_EDITS.get(test.name, [])
    if test.name in _CHAIN_DOCTESTS:
        edits = [*edits, *(row for row in _CHAIN_WANTS if row not in edits)]
    for source, before, after in edits:
        # A doctest can repeat the same command with different state. The
        # exact old want identifies the reviewed occurrence, preserving all
        # siblings; duplicate or changed occurrences still fail closed.
        examples = [e for e in test.examples if e.source == source and e.want == before]
        if len(examples) != 1:
            raise ValueError(
                f"Unreviewed upstream expectation drift: doctest {test.name}"
            )
        example = examples[0]
        example.want = replace_expected(example.want, before, after, test.name)
        # Doctest distinguishes ordinary output from an expected exception.
        # Use its parser on the reviewed WANT even if the kind has changed.
        new = doctest.DocTestParser._EXCEPTION_RE.match(example.want)
        example.exc_msg = new.group("msg") if new is not None else None


# No matching upstream expectation is replaced: these pinned regressions were
# found in the integration campaign, not in SymPy's shipped assertions. Keep
# the literal old outputs and certified counterexamples reviewable here.
# Tuple: (integrand, exact str of the 1.14.0 result, off-cut witness).
INTEGRAL_BRANCH_WITNESSES = (
    (
        "(x**2 - 1)**(3/4)",
        "x*exp(3*I*pi/4)*hyper((-3/4, 1/2), (3/2,), x**2)",
        "2-I/3",
    ),
    (
        "(x**2 - 1)**(1/3)",
        "x*exp(I*pi/3)*hyper((-1/3, 1/2), (3/2,), x**2)",
        "2-I/3",
    ),
    (
        "(x**3 - 1)**(1/3)",
        "x*exp(I*pi/3)*gamma(1/3)*hyper((-1/3, 1/3), (4/3,), x**3)/(3*gamma(4/3))",
        "2-I/3",
    ),
    ("log(-exp(x))", "x**2/2 + I*pi*x", "4*I"),
    (
        "log(x)*log(-x**2)",
        "2*x*log(x)**2 + x*(4 - I*pi) + (-4*x + I*pi*x)*log(x)",
        "389/485+874*I/291",
    ),
    ("log(x) + log(x*exp(x))", "x**2/2 + 2*x*log(x) - 2*x", "4*I"),
    ("log(x) + log(x**4)", "5*x*log(x) - 5*x", "-96/679+162*I/97"),
)
