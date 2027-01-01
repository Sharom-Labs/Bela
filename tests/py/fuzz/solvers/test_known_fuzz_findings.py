"""Differential-fuzzer findings in ``solve``, ``solveset``, ``limit`` and
their helpers, with neighbouring cases: bela gives SymPy's result or
raises SymPy's exception (compared by name). SymPy's outcomes are stored
references; bela always runs live. The symbols carry the fuzzer's
assumptions."""

import pytest
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from support.adoptions.nonfinite_solver_capabilities import nonfinite_solver_expected
from support.adoptions.original_nonzero_adoptions import original_nonzero_expected
from support.adoptions.solver_kernel_adoptions import solver_kernel_expected

SYMBOLS = {
    "x": {},
    "y": {},
    "z": {},
    "p": {"positive": True},
    "r": {"real": True},
    "k": {"integer": True},
    "q": {"rational": True},
    "w": {"nonzero": True},
    "B": {"commutative": False},
}

WIDE_LEGENDRE_CASES = (
    "solve(4 + legendre(Float('2.0e+10', 30), 4), x)",
    "solve(x/E + legendre(Float('2.0e+10', 60), -7), x)",
    "nsimplify(4 + legendre(Float('2.0e+10', 30), 4), rational=True)",
    "nsimplify(4 + legendre(Float('2.0e+10', 30), 4))",
)
WIDE_PIECEWISE_LIMIT = (
    "limit(Piecewise((Max(-1, 2)/(p*y*r), Ge(2, acoth(exp_polar(x)))),"
    " (Rational(-1, 2) - chebyshevt(Float('2.0e+10', 30), 2), True)), x, 0, '+-')"
)

OPEN_LIMITS = (
    "limit(Piecewise((0, Le(lowergamma(x, 1), 0)), (x, True)), x, -oo)",
    (
        "limit(Piecewise((0, Le(lowergamma(x, 1), 0)), (x, True))"
        " + Piecewise((0, Ge(y, x)), (2**64 + 1, True)), x, -oo)"
    ),
)

CASES = [
    # solve_linear_system row reduces over sring(eqs, field=True,
    # extension=True) (solve_lin_sys), not linsolve's sparse elimination.
    "solve(exp(re(x)/x), x)",
    "solve(exp(im(x)/x), x)",
    "solve(exp(re(x)/x) - 1, x)",
    "solve_linear_system(Matrix([[zoo, 1, 0], [1, -1, I*z]]), x, y)",
    "solve_linear_system(Matrix([[zoo, 1, 0], [1, -1, 1]]), x, y)",
    "solve([zoo*x + y, x - y - 1], [x, y])",
    "solve([0.5*x + y - 1, x - 2.5*y], [x, y])",
    "solve([0.5*x + y - z, x - 2.5*y], [x, y])",
    "solve([sqrt(2)*x + y - 1, x - y*sqrt(3)], [x, y])",
    "solve([x + y - z, x - y], [x, y, z])",
    "solve([x + y - 1, 2*x + 2*y - 2], [x, y])",
    "solve([x*I + y - 1, x - y], [x, y])",
    "solve([x + y*Float('0.1', 30) - 1, x - y], [x, y])",
    "solve([x + y, x - y, x + 2*y - 3], [x, y], particular=True)",
    # _tsolve's bivariate step takes _filtered_gens(lhs.as_poly(), sym):
    # a constant lhs is no polynomial (AttributeError on None).
    "solve(acosh(w - (-2)**Rational(-1, 2)), x)",
    "solve(acosh(w + sqrt(2)*I/2), x)",
    "solve(acosh(w + sqrt(3)*I/2), x)",
    "solve(asinh(w + sqrt(2)*I/2), x)",
    # Mul.as_coeff_mul() keeps a positive Float coefficient as a factor,
    # so equals recurses on 1.0*(...)**2 forever (Pow.is_constant).
    "solve((factorial(k)/Float('1.0') + 2)**2, x)",
    "solve((factorial(k)/Float('2.0') + 2)**2, x)",
    "solve((factorial(k) + 2)**2, x)",
    "(Float('4.0')*(Float('0.5')*factorial(k) + 1)**2).equals(0)",
    "(-Float('2.0')*(y + 1)).equals(0)",
    "(Rational(1, 2)*(y + 1)**2).equals(0)",
    "((k + 1)**2).is_constant()",
    "(2**k).is_constant()",
    "((y - y + 2)**k).is_constant(y)",
    "(sqrt(2)**3).is_constant()",
    # Piecewise conditions: periodicity recomposes decompogen's parts.
    "simplify(Piecewise((0, Lt(exp(hermite(x, x)), 0)), (x, True)))",
    "simplify(Piecewise((0, Lt(exp(sin(x)), 0)), (x, True)))",
    "periodicity(exp(re(hermite(x, x))), x)",
    "periodicity(exp(tan(2*x) - 1), x)",
    "periodicity(sin(x)**2 + cos(x), x)",
    "periodicity(sin(x**2), x)",
    "periodicity(sin(sin(x) + 1), x)",
    "periodicity(re(exp(I*x)), x)",
    # And._eval_subs raises an argument's error at once, before a stored
    # TypeError.
    (
        "limit(Piecewise((0, Le(lowergamma(x, 1), 0)), (x, True))"
        " + Piecewise((0, Ge(y, x)), (2**64 + 1, True)), x, -oo)"
    ),
    "limit(Piecewise((0, Le(lowergamma(x, 1), 0)), (x, True)), x, -oo)",
    "limit(Piecewise((0, Ge(y, x)), (1, True)), x, -oo)",
    # nsimplify's as_int(expr) formats its ValueError with str(expr),
    # whose numerical term ordering can raise first.
    *WIDE_LEGENDRE_CASES,
    "nsimplify(Float('0.25') + legendre(3, Rational(1, 2)), rational=True)",
    "nsimplify(x + Float('0.5'), rational=True)",
    # _solveset's f.expand() raises (sin's sign extraction of a
    # noncommutative argument never ends).
    "solveset(sin(1 - (B + x)), x)",
    "solveset(cos(2 - B - x), x)",
    "solveset(sin(x - B), x)",
    "solveset(sin(x) - B, x)",
    "solveset(sin(1 - x), x)",
    WIDE_PIECEWISE_LIMIT,
    # MinMaxBase._new_args_filter's is_extended_real query raises its
    # numerical probe's error (mpmath's fresnelc(nan)) before the
    # argument's ValueError.
    "solve(Max(fresnelc(((z/o)/Integer(5))), exp(Float('-2.5', 5))), x)",
    "solve(Min(fresnels(z/o), 1), x)",
    "solve(Max(erf(z/o), 1), x)",
    "Max(fresnelc(z/o), 1).is_constant(simplify=False)",
    "Max(fresnelc(z/o), I).is_constant()",
    # A Piecewise that simplification leaves without pieces.
    "solve(Piecewise(((Float('-0.0', 60)*y), Eq(y, Float('-0.0'))), ((y*E*x), True)), x)",
    "solve(Piecewise((0, Eq(y, 0)), (x*y, True)), x)",
    "solve(Piecewise((0, Eq(y, 1)), (x**2*(y-1), True)), x)",
    "solve(Piecewise((0, Eq(y, 0)), (x + y, True)), x)",
    "solve(Piecewise((0, Eq(x, 0)), (x, True)), x)",
    # cancel's monomial-denominator GCD over sring's generators:
    # decompose_power's huge exponents of p**(1/N) and exp(y*z**2).
    "solve(Rational(3, 4) + Float('-2.5') + y + p + k + x - p**(Float('1e-20')*Integer(-2)), x)",
    "solve(x + y - p**Rational(-1, 2**70), x)",
    (
        "solve(sech(75*x**2*y*z**2)*(x - 18446744073709551621)*(z*y/x)"
        "*(n*chebyshevt(Rational(3, 4), -7))*asin(Abs(y))*E, x)"
    ),
    "solve(sech(2**70*y*z**2)*(x - 3), x)",
    "simplify((exp(2**71*y) + 1)*exp(-2**70*y)/2)",
    # checksol's numerical test: a function evaluated through _eval_evalf
    # claims full accuracy, so its value bounds no error (acoth near 1).
    "solve((acoth((-x)) + (exp(Integer(3)) + Integer(1)) + Float('0.1')), x)",
    "solve(acoth(-x) + exp(3) + Rational(11,10), x)",
    "solve(atanh(x) - exp(3) - 1, x)",
    "checksol(acoth(x) - 25, x, coth(25))",
    "checksol(acoth(x) - 25, x, coth(24))",
    # mpmath's besseli converts the series parameter n + 1 before summing a
    # nan argument: an infinite or nan order raises ValueError.
    (
        "solve(besseli(log(y*Rational(-5, 6)) + Integer(-7)/Float('-0.0', 60) - 11,"
        " cos((p + k - 1)*(n + nan + y))), x)"
    ),
    "besseli(nan, nan).evalf(2)",
    "besseli(oo, nan).evalf(2)",
    "besseli(2, nan).evalf(2)",
    "besseli(Rational(1, 3), nan).evalf(2)",
    "besseli(I, nan).evalf(2)",
    # _solve's Piecewise branch asks expr.is_zero: assumption queries that
    # raise their numerical probes' errors.
    (
        "solve(Piecewise((Abs(tan(lowergamma(z, Float('2.0e+10')))), Ge((Float('-2.5')"
        "*sin(Rational(-1, 2)))**(-1), exp(k)*k - (x + Rational(-5, 6))*k**Rational(-1, 2))),"
        " (fresnelc(-2/(n*nan)), True)), x)"
    ),
    "solve(Piecewise((x, x > 1), (fresnelc(nan), True)), x)",
    "solve(Piecewise((x - 1, x > 1), (x - x, True)), x)",
    "solve(Piecewise((x - 1, x > 1), (y - y, True)), x)",
    # _solve_modular reads f.as_coefficients_dict()[modterm]: a modterm that
    # is no term's non-numeric part gives the defaultdict's int 0.
    "solveset(x*(exp(x) + z/csch(y) + Mod(y/x, o + k))*(p - 12), x)",
    (
        "solveset(Piecewise((z*tan(2**64 + 1), Ne(log(-1), dirichlet_eta(y) + Rational(2, 3)/y)),"
        " (sin(x) + Mod(x, 2), True))**(-2), x)"
    ),
    "solveset(Mod(x, 3) - 1, x, S.Integers)",
    "solveset(2*Mod(x, 3) - 1 + x*Mod(x, 3), x, S.Integers)",
    "solveset(1 - 2*Mod(x, 5), x, S.Integers)",
    # simultaneous subs stops at a step that raised: the Piecewise's
    # canonical conditions keep flipping until RecursionError.
    "solve(Piecewise((q, Le(r**4, I - z)), (4, True)), x)",
    "solve(Piecewise((q, Le(r**2, I - z)), (4, True)), x)",
    "solve(Piecewise((q, Le(r, I - z)), (4, True)), x)",
    "Piecewise((q, Le(r**4, I - z)), (4, True)).is_constant(simplify=False)",
    # The inequality solvers subtract ie.rhs from ie.lhs as Python does:
    # AccumBounds absorbs a real term, and the interval is no polynomial
    # (periodicity then recurses on the AccumBounds).
    "solve(Piecewise((0, Le(-q + sin(1), sin(oo))), (p, True)), x)",
    (
        "solve(Piecewise((factorial(r**3), Le(Rational(-5, 6)*q + sin(Rational(7, 3)),"
        " sin(oo))), (Float('1.0', 30)*p + Rational(7, 3) + z, True)), x)"
    ),
    "solve(Piecewise((0, Le(r, AccumBounds(-1, 1))), (p, True)), x)",
    "solve(Piecewise((0, Le(r + 1, AccumBounds(2, 3))), (p, True)), x)",
    "solve_univariate_inequality(r + AccumBounds(-1, 1) < 2, r)",
    # periodicity(rel) takes rel.lhs - rel.rhs with Python's dispatch: an
    # AccumBounds side absorbs the symbol (decompogen then recurses).
    "solveset(Piecewise((0, Eq(x, cos(oo))), (Piecewise((1, Ne(x, r)), (-2, True)), True)), x)",
    (
        "solveset(Piecewise((sqrt(r), Eq(((2**64 + 1 - q)/(-1 - EulerGamma))**2,"
        " cos(gamma(log(oo))))), (Piecewise((Abs(p), Ne(exp(y), Piecewise((1, Ne(x, r)),"
        " (-2, True)))), (pi + y, True))**tan(y/r), True)), x)"
    ),
    "periodicity(Eq(r, cos(oo)), r)",
    "periodicity(Eq(sin(r), AccumBounds(0, 1)), r)",
    "periodicity(Eq(r, 2), r)",
    "periodicity(sin(r) < 1, r)",
    "solveset(Piecewise((0, Eq(x, 2)), (1, True)), x)",
    # _solveset's `a/m + h` uses Python's operators: the bounds absorb the
    # real dummy, and mapping it back to a nonreal symbol raises.
    "solveset(x + AccumBounds(-1, 1), x, S.Reals)",
    "solveset(x + AccumBounds(-1, 1), x)",
    "solveset(2*x + AccumBounds(-1, 1), x, S.Reals)",
    "solveset(x*p + AccumBounds(-1, 1), x, S.Reals)",
    "solveset(x - AccumBounds(0, 1) + 1, x, S.Reals)",
    "solveset(r + AccumBounds(-1, 1), r, S.Reals)",
    "reduce_inequalities(x + AccumBounds(-1, 1) <= 0, x)",
    "reduce_inequalities(x + AccumBounds(-1, 1) > 2, x)",
    # _solve's Piecewise branch skips a candidate whose condition raises
    # TypeError in subs or simplify (bounds compared with a nonreal side).
    "solve(Piecewise((x**2, Ge(y, cos(-oo + x))), (Rational(2, 3), True)), x)",
    (
        "solve(Piecewise((x**2, Ge(harmonic(r)**2, cos(x - oo))), (1, True))"
        "/Ci(Rational(1, 3)), x)"
    ),
    "solve(Piecewise((x - 1, Ge(y, cos(-oo + x))), (2, True)), x)",
    "solve(Piecewise((x - 1, Lt(y, sin(x + oo))), (x + 2, True)), x)",
    "solve(Piecewise((x**2 - 1, Ge(r, cos(-oo + x))), (2, True)), x)",
    # _tsolve's lhs.rewrite(exp) raises what arg's atan2 comparison raises
    # (is_comparable evaluates uppergamma(-oo, 100): mpmath's ValueError).
    "solve(p + besselj(sqrt(3)*x, 1/uppergamma(-oo, 100)), x)",
    (
        "solve((p + k)*atan2(Float('3.14159'), k) + besselj((12/z)**Rational(3, 2),"
        " Float('3.14159')/uppergamma(-oo, 100)), x)"
    ),
    "solve(y + besselj(sqrt(2)*z, 2/uppergamma(-2, 3)), x)",
]


WITHOUT_A_VALUE = {
    "besseli(nan, nan).evalf(2)": "nan",
    "besseli(oo, nan).evalf(2)": "nan",
    "solve((p + k)*atan2(Float('3.14159'), k) + besselj((12/z)**Rational(3, 2), Float('3.14159')/uppergamma(-oo, 100)), x)": "[]",
    "solve(Piecewise((x, x > 1), (fresnelc(nan), True)), x)": "[]",
    "solve(p + besselj(sqrt(3)*x, 1/uppergamma(-oo, 100)), x)": "ERR NotImplementedError",
}

# SymPy takes numbers out of the difference in `equals` again and again.
ENDLESS_IN_SYMPY = {
    "solve((factorial(k)/Float('1.0') + 2)**2, x)": "[]",
    "solve((factorial(k)/Float('2.0') + 2)**2, x)": "[]",
    "(Float('4.0')*(Float('0.5')*factorial(k) + 1)**2).equals(0)": "False",
}


# The order of `I - z` and a power isn't decided for complex numbers.
# Bounds that an inequality can't be decided for: the exception is another one.
UNDECIDED_BOUNDS = (
    "solve(Piecewise((0, Le(r, AccumBounds(-1, 1))), (p, True)), x)",
    "solve(Piecewise((0, Le(r + 1, AccumBounds(2, 3))), (p, True)), x)",
)
NOT_COMPARABLE = (
    "Piecewise((q, Le(r**4, I - z)), (4, True)).is_constant(simplify=False)",
    "solve(Piecewise((q, Le(r**4, I - z)), (4, True)), x)",
    "solve(Piecewise((q, Le(r**2, I - z)), (4, True)), x)",
)


def run(M, src):
    ns = public(M)
    ns.update({n: M.Symbol(n, **a) for n, a in SYMBOLS.items()})
    try:
        v = eval(src, ns)
        # Dummy indices differ between the libraries: print those.
        if isinstance(v, M.Basic) and not v.atoms(M.Dummy):
            return M.srepr(v)
        return str(v)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


# Simplification leaves an expression without pieces, whose arguments SymPy takes
# for pieces.
LEFT_AS_ONE_PIECE = {
    "solve(Piecewise(((Float('-0.0', 60)*y), Eq(y, Float('-0.0'))), ((y*E*x), True)), x)",
    "solve(Piecewise((0, Eq(y, 0)), (x*y, True)), x)",
    "solve(Piecewise((0, Eq(y, 1)), (x**2*(y-1), True)), x)",
    "solve(Piecewise((0, Eq(x, 0)), (x, True)), x)",
}


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, stored_sympy_reference):
    if src == "solve(exp(re(x)/x) - 1, x)":
        # The pinned result gives a rule for x in terms of im(x), and
        # does not exclude x=0 where the equation is undefined.
        x = sympy_bela.Symbol("x")
        f = sympy_bela.exp(sympy_bela.re(x) / x) - 1
        assert f.subs(x, sympy_bela.I) == 0 and f.subs(x, 0) is sympy_bela.nan
        with pytest.raises(NotImplementedError):
            sympy_bela.solve(f, x)
        return

    def reference():
        import sympy

        return run(sympy, src)

    expected = stored_sympy_reference(
        "solver regression outcome: repr, str with dummy names, or exception class",
        {"source": src, "symbols": SYMBOLS},
        reference,
    )
    expected = solver_kernel_expected(("known", src), expected)
    expected = original_nonzero_expected(("known", src), expected)
    expected = nonfinite_solver_expected(("linear", src), expected)
    actual = run(sympy_bela, src)
    if src in WITHOUT_A_VALUE:
        # A function has no value at its argument, for which SymPy raises.
        assert expected in {"ERR ValueError", "ERR TypeError"}
        expected = WITHOUT_A_VALUE[src]
    if src in LEFT_AS_ONE_PIECE:
        assert expected in {"ERR TypeError", "[]"}
        expected = "[0]"
    if src in ENDLESS_IN_SYMPY:
        assert expected == "ERR RecursionError"
        expected = ENDLESS_IN_SYMPY[src]
    if src in UNDECIDED_BOUNDS:
        assert expected == "ERR TypeError" and actual in (
            "ERR TypeError",
            "ERR ValueError",
        )
        return
    if src in NOT_COMPARABLE:
        assert expected == "ERR RecursionError" and actual == "ERR TypeError"
        return
    if src in OPEN_LIMITS:
        # The condition can't be decided near -oo.
        assert expected == "ERR NotImplementedError"
        assert actual.startswith("Limit(")
        return
    assert actual == expected


def test_lowergamma_to_the_left_of_zero():
    """SymPy ends with a RecursionError: mpmath's upper and lower function call each other."""
    p, x = (
        sympy_bela.Symbol("p", **SYMBOLS["p"]),
        sympy_bela.Symbol("x", **SYMBOLS["x"]),
    )
    small = sympy_bela.lowergamma(100 + p, sympy_bela.Float("-2e-20"))
    assert sympy_bela.solve(sympy_bela.erfc(small), x) == []
    assert sympy_bela.erfc(small).is_constant() is not True
    assert (
        sympy_bela.lowergamma(100 + p, sympy_bela.Rational(-1, 2)).is_constant()
        is not True
    )
