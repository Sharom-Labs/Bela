"""Independent residual checks for the native linear ODE opt-in."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("k", [-1, 0, 1])
def test_native_linear_normal(k):
    x = sympy_bela.Symbol("x")
    y = sympy_bela.Function("y")(x)
    # y = exp(x**2)*u transforms this to u'' + k*u = x.
    ode = (
        y.diff(x, 2) - 4 * x * y.diff(x) + (4 * x**2 - 2 + k) * y - x * sympy_bela.exp(x**2)
    )
    native = dsolve_native
    result = native(ode, y)
    ode_ref, result_ref = [sympy.sympify(sympy_bela.srepr(expr)) for expr in (ode, result)]
    assert sympy.checkodesol(ode_ref, result_ref) == (True, 0)
    assert len(result_ref.free_symbols - {sympy.Symbol("x")}) == 2


def test_compat_still_uses_sympy_constant_form():
    def run(module, f):
        x = module.Symbol("x")
        y = module.Function("y")(x)
        return module.srepr(f(y.diff(x, 2) + y - x, y))

    assert run(sympy_bela, sympy_bela.dsolve) == run(sympy, sympy.dsolve)
    assert run(sympy_bela, dsolve_native) == run(sympy_bela, sympy_bela.dsolve)


def test_reduction_of_order_with_nonconstant_potential():
    x = sympy_bela.Symbol("x")
    y = sympy_bela.Function("y")(x)
    ode = y.diff(x, 2) + x * y.diff(x) - 1
    native = dsolve_native
    result = sympy.sympify(sympy_bela.srepr(native(ode, y)))
    ref = sympy.sympify(sympy_bela.srepr(ode))
    assert len(result.rhs.atoms(sympy.Integral)) == 2
    assert sympy.checkodesol(ref, result) == (True, 0)


@pytest.mark.parametrize("forcing", ["resonant", "rational_exponential"])
def test_native_monic_constant_original_residual(forcing):
    x = sympy_bela.Symbol("x")
    y = sympy_bela.Function("y")(x)
    if forcing == "resonant":
        ode = (
            y.diff(x, 2)
            + 3 * y.diff(x)
            + 2 * y
            - x * (sympy_bela.exp(-x) - sympy_bela.exp(-2 * x))
        )
    else:
        ode = y.diff(x, 2) - y - 4 * sympy_bela.exp(-x) / (1 - sympy_bela.exp(-2 * x))
    native = dsolve_native
    result = native(ode, y)
    ode_ref, result_ref = [sympy.sympify(sympy_bela.srepr(expr)) for expr in (ode, result)]
    assert sympy.checkodesol(ode_ref, result_ref) == (True, 0)
    assert len(result_ref.free_symbols - {sympy.Symbol("x")}) == 2


@pytest.mark.parametrize("singular", [False, True])
def test_native_inhomogeneous_requested_jet(singular):
    from just.benchmarks.cas_suite.ode_series_check import formal_jet

    x = sympy_bela.Symbol("x")
    y = sympy_bela.Function("y")(x)
    if singular:
        ode = x**2 * y.diff(x, 2) + x * y.diff(x) - y / 9 - x
    else:
        ode = y.diff(x, 2) + x * y.diff(x) - sympy_bela.cos(x)
    native = dsolve_native
    result = native(ode, y, hint="2nd_power_series_regular", n=6)
    ode_ref, result_ref, y_ref = [
        sympy.sympify(sympy_bela.srepr(expr)) for expr in (ode, result, y)
    ]
    assert formal_jet(ode_ref, result_ref, y_ref, {}, sympy)["verdict"] == "checked_jet"


def test_native_forced_indicial_resonance_is_not_a_taylor_jet():
    x = sympy_bela.Symbol("x")
    y = sympy_bela.Function("y")(x)
    native = dsolve_native
    # A constant forcing hits the zero indicial root; a log is required.
    with pytest.raises((NotImplementedError, ValueError)):
        native(
            x**2 * y.diff(x, 2) + x * y.diff(x) - 1, y, hint="2nd_power_series_regular"
        )


def test_power_chart_polynomial_forcing():
    x = sympy_bela.Symbol("x")
    y = sympy_bela.Function("y")(x)
    ode = x * y.diff(x, 2) - y.diff(x) - 4 * x**3 * y - 8 * x**5
    native = dsolve_native
    ref, result = [sympy.sympify(sympy_bela.srepr(expr)) for expr in (ode, native(ode, y))]
    assert sympy.checkodesol(ref, result) == (True, 0)
    assert len(result.free_symbols - {sympy.Symbol("x")}) == 2


@pytest.mark.parametrize("shifted_basis", [False, True])
def test_anchored_reduction_checks_original_equation_and_initial_data(shifted_basis):
    from just.benchmarks.cas_suite.ode_syntax import Constructor
    from just.benchmarks.cas_suite.ode_verify import explicit_quadrature_residual

    x = sympy_bela.Symbol("x")
    f = sympy_bela.Function("f")
    y = f(x)
    if shifted_basis:
        ode = (
            (x + 1) ** 2 * y.diff(x, 2)
            - 2 * (x + 1) * y.diff(x)
            - (x**2 + 2 * x - 1) * y
            - (x + 1) ** 3 * sympy_bela.exp(x)
        )
        initial_slope = -1
    else:
        ode = (
            (3 * x - 1) * y.diff(x, 2)
            - (3 * x + 2) * y.diff(x)
            - (6 * x - 8) * y
            - (3 * x - 1) ** 2 * sympy_bela.exp(2 * x)
        )
        initial_slope = 2
    native = dsolve_native
    answer = native(ode, y, ics={f(0): 1, sympy_bela.Subs(y.diff(x), x, 0): initial_slope})
    constructor = Constructor(sympy)
    residual, branch, func = (
        constructor.candidate(sympy_bela.srepr(e)) for e in (ode, answer, y)
    )
    t = func.args[0]
    assert explicit_quadrature_residual(residual, branch, func, sympy)
    assert branch.rhs.subs(t, 0).doit() == 1
    assert branch.rhs.diff(t).subs(t, 0).doit() == initial_slope


@pytest.mark.parametrize("root", ["double", "complex", "negative_double"])
def test_forced_regular_jet_retains_both_indicial_modes(root):
    from just.benchmarks.cas_suite.ode_series_check import formal_jet

    x = sympy_bela.Symbol("x")
    y = sympy_bela.Function("y")(x)
    if root == "double":
        ode = x * y.diff(x, 2) + y.diff(x) - 2 * x * y - x**2
    elif root == "complex":
        ode = x**2 * y.diff(x, 2) + x * y.diff(x) + (x + 12) * y - x - x**2
    else:
        ode = (
            x**2 * (x + 1) * y.diff(x, 2)
            + x * (x**2 + 3) * y.diff(x)
            + y
            - x
            + 2 * x**2
        )
    native = dsolve_native
    answer = native(ode, y, hint="2nd_power_series_regular", x0=0, n=6)
    ref, solution, f = (sympy.sympify(sympy_bela.srepr(e)) for e in (ode, answer, y))
    assert len(solution.free_symbols - {f.args[0]}) == 2
    assert solution.rhs.getO().getn() == 6
    if root != "complex":
        assert solution.rhs.has(sympy.log)
    report = formal_jet(ref, solution, f, {}, sympy)
    assert report["verdict"] == "checked_jet", report


def test_native_homogeneous_complex_indicial_jet():
    from just.benchmarks.cas_suite.ode_series_check import formal_jet

    x = sympy_bela.Symbol("x")
    f = sympy_bela.Function("f")(x)
    ode = x**2 * f.diff(x, 2) + x * f.diff(x) + (1 - x) * f
    solve = dsolve_native
    jet = solve(ode, f, hint="2nd_power_series_regular", n=6)
    eq, candidate, func = (sympy.sympify(sympy_bela.srepr(v)) for v in (ode, jet, f))
    assert len(candidate.free_symbols - set(func.args)) == 2
    assert formal_jet(eq, candidate, func, {}, sympy)["verdict"] == "checked_jet"


@pytest.mark.parametrize(
    "case",
    ["resonant_log", "resonant_no_log", "removable", "shifted_ivp", "irrational"],
)
def test_native_linear_symmetry_jet(case):
    from just.benchmarks.cas_suite.ode_series_check import formal_jet

    x = sympy_bela.Symbol("x")
    y = sympy_bela.Function("y")(x)
    hint = "2nd_power_series_regular"
    point = 0
    ics = {}
    if case == "resonant_log":
        ode = x**2 * y.diff(x, 2) + x * y
    elif case == "resonant_no_log":
        ode = x**2 * y.diff(x, 2) + x**2 * y
    elif case == "removable":
        # The regularized coefficients are x*cot(x) and x/sin(x).
        ode = sympy_bela.sin(x) * y.diff(x, 2) + sympy_bela.cos(x) * y.diff(x) + y / x
    elif case == "irrational":
        ode = x**2 * y.diff(x, 2) + x * y.diff(x) - (x + 2) * y
    else:
        ode = (x + 3) * y.diff(x, 2) + (2 * x + 1) * y.diff(x) + (x - 2) * y
        point = -1
        ics = {y.func(point): 1, sympy_bela.Subs(y.diff(x), x, point): 0}
    answer = dsolve_native(ode, y, hint=hint, x0=point, n=6, ics=ics)

    def ref(e):
        return sympy.sympify(sympy_bela.srepr(e))

    solution = ref(answer)
    assert solution.rhs.has(sympy.log) == (case == "resonant_log")
    assert len(solution.free_symbols - ref(y).free_symbols) == (0 if ics else 2)
    report = formal_jet(
        ref(ode),
        solution,
        ref(y),
        {ref(k): sympy.sympify(v) for k, v in ics.items()},
        sympy,
    )
    assert report["verdict"] == "checked_jet", report


@pytest.mark.parametrize("coordinate", ["trigonometric", "logarithmic"])
def test_native_elementary_linear_symmetry_basis(coordinate):
    x = sympy_bela.Symbol("x", positive=True)
    y = sympy_bela.Function("y")(x)
    if coordinate == "trigonometric":
        sin, cos = sympy_bela.sin(x), sympy_bela.cos(x)
        ode = 4 * x**2 * sin * y.diff(x, 2) - 4 * x * (x * cos + sin) * y.diff(x)
        ode += (2 * x * cos + 3 * sin) * y
        point = 1
    else:
        log = sympy_bela.log(x)
        ode = x**2 * log**2 * y.diff(x, 2) - 2 * x * log * y.diff(x) + (log + 2) * y
        point = 2
    answer = dsolve_native(ode, y)
    original, candidate, func = (
        sympy.sympify(sympy_bela.srepr(expr)) for expr in (ode, answer, y)
    )
    (z,) = func.args
    c1, c2 = sorted(candidate.free_symbols - {z}, key=str)
    u, v = [candidate.rhs.diff(c) for c in (c1, c2)]
    assert (
        sympy.simplify((u * v.diff(z) - v * u.diff(z)).subs(z, point)).is_zero is False
    )
    assert sympy.simplify(original.subs(func, candidate.rhs).doit()) == 0


def test_native_shifted_euler_reduction_preserves_ivp():
    from just.benchmarks.cas_suite.ode_syntax import Constructor
    from just.benchmarks.cas_suite.ode_verify import explicit_quadrature_residual

    x = sympy_bela.Symbol("x")
    y = sympy_bela.Function("y")(x)
    z = x - 1
    ode = z**2 * y.diff(x, 2) - 2 * z * y.diff(x) + 2 * y - z**2
    native = dsolve_native
    answer = native(ode, y, ics={y.func(0): 3, sympy_bela.Subs(y.diff(x), x, 0): -6})
    c = Constructor(sympy)
    ref, solution, func = (c.candidate(sympy_bela.srepr(e)) for e in (ode, answer, y))
    t = func.args[0]
    assert explicit_quadrature_residual(ref, solution, func, sympy)
    assert solution.rhs.subs(t, 0).doit() == 3
    assert solution.rhs.diff(t).subs(t, 0).doit() == -6


def test_native_resonant_irrational_indicial_pair():
    from just.benchmarks.cas_suite.ode_series_check import formal_jet

    x = sympy_bela.Symbol("x")
    y = sympy_bela.Function("y")(x)
    ode = (
        x**2 * y.diff(x, 2)
        + (1 - 2 * sympy_bela.sqrt(5)) * x * y.diff(x)
        + (sympy_bela.Rational(19, 4) - 3 * x**2) * y
    )
    native = dsolve_native
    jet = native(ode, y, hint="2nd_power_series_regular")
    ref, solution, func = (sympy.sympify(sympy_bela.srepr(e)) for e in (ode, jet, y))
    assert len(solution.free_symbols - func.free_symbols) == 2
    report = formal_jet(ref, solution, func, {}, sympy)
    assert report["verdict"] == "checked_jet", report


@pytest.mark.parametrize("case", ["rank_one", "ramified", "monic_pole"])
def test_native_irregular_exponential_jet(case):
    from just.benchmarks.cas_suite.ode_series_check import formal_jet

    x = sympy_bela.Symbol("x")
    y = sympy_bela.Function("y")(x)
    if case == "monic_pole":
        ode = y.diff(x, 2) + 2 * y.diff(x) / (x * (x - 3)) - y / (x**3 * (x + 3))
    elif case == "ramified":
        ode = 3 * x**3 * y.diff(x, 2) + 2 * x**2 * y.diff(x) + (1 - x**2) * y
    else:
        ode = x**2 * y.diff(x, 2) + sympy_bela.cos(x) * y.diff(x) + x * y
    jet = dsolve_native(ode, y, hint="2nd_power_series_regular")
    ref, solution, func = (sympy.sympify(sympy_bela.srepr(e)) for e in (ode, jet, y))
    assert len(solution.free_symbols - func.free_symbols) == 2
    report = formal_jet(ref, solution, func, {}, sympy)
    assert report["verdict"] == "checked_jet", report


def test_native_symbolic_frobenius_checks_all_indicial_strata():
    from just.benchmarks.cas_suite.ode_series_check import formal_jet
    from just.benchmarks.cas_suite.ode_syntax import Constructor

    x = sympy_bela.Symbol("x")
    y = sympy_bela.Function("y")(x)
    p = sympy_bela.Function("p")(x)
    q = sympy_bela.Function("q")(x)
    ode = x**2 * y.diff(x, 2) + x * p * y.diff(x) + q * y
    native = dsolve_native
    jet = native(ode, y, hint="2nd_power_series_regular", n=6)
    builder = Constructor(sympy)
    eq, solution, func = (builder.candidate(sympy_bela.srepr(e)) for e in (ode, jet, y))
    report = formal_jet(eq, solution, func, {}, sympy)
    assert report["verdict"] == "checked_jet", report
    assert report["formal_coefficient_field"]
    # Perturb one coefficient without changing the indicial mode, leading
    # coefficient, or tail. This must fail on the residual, not the shape.
    (local_x,) = func.args
    first, *other = solution.rhs.args
    body, condition = first.args
    c1 = sympy.Symbol("C1")
    mode = body.coeff(c1)
    factors = list(sympy.Mul.make_args(mode))
    (amplitude,) = [factor for factor in factors if factor.has(sympy.Order)]
    factors.remove(amplitude)
    changed = sympy.Add(*amplitude.args, local_x, evaluate=False)
    perturbed = body - c1 * mode + c1 * sympy.Mul(*factors, changed)
    bad = sympy.Eq(
        func, sympy.Piecewise((perturbed, condition), *other, evaluate=False)
    )
    report = formal_jet(eq, bad, func, {}, sympy)
    assert report["verdict"] == "wrong", report
    assert report["reason"] == "nonzero coefficient at degree 1 in stratum 0"
