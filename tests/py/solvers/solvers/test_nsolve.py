"""nsolve (mpmath's findroot ported to Rust), compared with SymPy."""

import importlib

import mpmath
import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def run(m, case):
    ns = {k: getattr(m, k) for k in ("sin", "cos", "exp", "sqrt", "pi", "I", "Eq")}
    ns.update(Matrix=m.Matrix, Piecewise=m.Piecewise, Integral=m.Integral)
    ns["nsolve"] = importlib.import_module(m.__name__ + ".solvers").nsolve
    ns.update(zip(("x", "y", "z"), m.symbols("x y z"), strict=True))
    dps = mpmath.mp.dps
    try:
        v = eval(case, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"
    finally:
        assert mpmath.mp.dps == dps
    if isinstance(v, list):
        return [{m.srepr(k): m.srepr(w) for k, w in d.items()} for d in v]
    if isinstance(v, m.MatrixBase):
        return [m.srepr(e) for e in v]
    return m.srepr(v)


CASES = [
    "nsolve(sin(x), 2)",
    "nsolve(Eq(2*x, 2), x, -10)",
    "nsolve(x**2 - pi, x, 3, prec=50)",
    "nsolve((x**2 + 3*x + 2)/(x + 2), -2.1)",
    "nsolve(Integral(x*y, (x, 5, 0)), y, 2)",
    "nsolve(Integral(x*y, (x, 0, 2)), y, 2, prec=50)",
    "nsolve(Integral(x*y - 1, (x, 0, 5)), y, 2)",
    "nsolve(x**3 - 2, x, (1, 2))",
    "nsolve([x**2 + y**2 - 5, x**2 - y**2 + 1], [x, y], [1, 1])",
    "nsolve((y**2 - x, x**2 - pi), (x, y), (3, 3), prec=40)",
    # (a root at z = 0 comes out as rounding noise, which depends on how
    # the function is evaluated: evalf here, lambdified mpmath in SymPy)
    "nsolve([-x + 2*y, (x**2 + x*(y**2 - 2) - 4*y)/(x + 4)], [x, y], (1, 1))",
    "nsolve(x, (-1, 1), method='bisect')",
    "nsolve(x + y, 1)",
    "nsolve(x, 1, solver='nope')",
    "nsolve(x**2 + 1, 1)",
]


@pytest.mark.parametrize("case", CASES)
def test_matches_sympy(case):
    assert run(sympy_bela, case) == run(sympy, case)


@pytest.mark.parametrize("dictionary", (False, True))
def test_numeric_matrix_and_dict(dictionary):
    nsolve = importlib.import_module("sympy_bela.sympy.solvers").nsolve
    x, y = sympy_bela.symbols("x y")
    result = nsolve([x + y - 3, x - y - 1], [x, y], [1, 1], dict=dictionary)
    if dictionary:
        assert isinstance(result, list) and isinstance(result[0], dict)
        assert set(result[0]) == {x, y}
        assert [float(result[0][v]) for v in (x, y)] == [2, 1]
    else:
        assert isinstance(result, sympy_bela.MutableDenseMatrix)
        assert result.shape == (2, 1)
        assert list(map(float, result)) == [2, 1]


def test_numeric_precision_is_restored():
    nsolve = importlib.import_module("sympy_bela.sympy.solvers").nsolve
    reference = importlib.import_module("sympy.solvers").nsolve
    x = sympy_bela.Symbol("x")
    before = mpmath.mp.prec
    result = nsolve(x**2 - 2, 1, prec=45)
    assert str(result) == str(reference(sympy.Symbol("x") ** 2 - 2, 1, prec=45))
    assert mpmath.mp.prec == before
    with pytest.raises(ValueError):
        nsolve(x, 1, prec=45, solver="bad")
    assert mpmath.mp.prec == before
    with mpmath.workdps(30):
        actual = nsolve(x**2 - 2, 1)
        assert str(actual) == str(reference(sympy.Symbol("x") ** 2 - 2, 1))


@pytest.mark.parametrize("multiplicity, prec", [(2, 15), (3, 35), (5, 35)])
def test_multiple_root_is_found_to_the_requested_accuracy(multiplicity, prec):
    x = sympy_bela.Symbol("x")
    # sqrt(2) is the isolated positive root, independent of the multiplicity.
    root = sympy_bela.nsolve((x**2 - 2) ** multiplicity, x, 1, prec=prec, maxsteps=150)
    assert abs(root - sympy_bela.sqrt(2).evalf(40)) < sympy_bela.Rational(
        1, 10 ** (prec - 2)
    )


@pytest.mark.parametrize(
    ("solver", "start"),
    [
        ("newton", 1),
        ("mnewton", 1),
        ("halley", 1),
        ("anewton", 1),
        ("muller", (1, 2, 3)),
        ("bisect", (1, 2)),
        ("illinois", (1, 2)),
        ("anderson", (1, 2)),
        ("pegasus", (1, 2)),
        ("ridder", (1, 2)),
    ],
)
def test_named_scalar_solver_finds_positive_root(solver, start):
    x = sympy_bela.Symbol("x")
    root = sympy_bela.nsolve(x**2 - 2, x, start, solver=solver)
    assert float(root) == pytest.approx(2**0.5, rel=1e-13, abs=0)


def test_bisection_checks_residual_when_step_limit_is_reached():
    x = sympy_bela.Symbol("x")
    with pytest.raises(ValueError, match="within given tolerance"):
        sympy_bela.nsolve(x**2 - 2, (1, 2), solver="bisect", maxsteps=1)
    assert (
        sympy_bela.nsolve(x**2 - 2, (1, 2), solver="bisect", maxsteps=1, verify=False)
        == 1.25
    )


def test_muller_can_step_from_real_guesses_to_a_complex_root():
    x = sympy_bela.Symbol("x")
    root = sympy_bela.nsolve(x**2 + 1, (0, 1, 2), solver="muller")
    assert complex(root) ** 2 == pytest.approx(-1)


def test_nsolve_mdnewton_accepts_a_named_system_solver():
    x, y = sympy_bela.symbols("x y")
    root = sympy_bela.nsolve([x + y - 3, x - y - 1], [x, y], [0, 0], solver="mdnewton")
    assert list(map(float, root)) == [2, 1]


@pytest.mark.parametrize("prec", [15, 50, 100, 400])
@pytest.mark.parametrize(
    "solver", ["bisect", "illinois", "anderson", "pegasus", "ridder"]
)
def test_interval_solvers_reach_the_requested_precision(solver, prec):
    x = sympy_bela.Symbol("x")
    root = sympy_bela.nsolve(x**2 - 2, x, (1, 2), solver=solver, prec=prec)
    error = root.n(prec + 10) - sympy_bela.sqrt(2).n(prec + 10)
    assert abs(error) < sympy_bela.Float(10, prec) ** (2 - prec)


@pytest.mark.parametrize(
    ("assumption", "start", "sign"), [("positive", -1, 1), ("negative", 1, -1)]
)
def test_nsolve_retries_from_the_declared_half_line(assumption, start, sign):
    s = sympy_bela
    p = s.Symbol("p", **{assumption: True})
    root = s.nsolve(p**2 - 2, p, start)
    assert sign * root > 0
    assert abs(root**2 - 2) < 1e-12
    plain = s.Symbol("p")
    assert sign * s.nsolve(plain**2 - 2, plain, start) < 0


def test_nsolve_retries_a_system_in_the_declared_quadrant():
    s = sympy_bela
    x, y = s.symbols("x y", positive=True)
    rx, ry = s.nsolve([y - x**2, y - 2], [x, y], [-1, -5])
    assert rx > 0 and ry > 0
    assert abs(ry - 2) < 1e-12
    assert abs(ry - rx**2) < 1e-12


def test_nsolve_validates_a_discrete_root_in_the_original_equation():
    s = sympy_bela
    p = s.Symbol("p", integer=True, negative=True)
    assert float(s.nsolve(p**2 - 9, p, 2)) == -3.0
    with pytest.raises(ValueError, match="declared assumptions"):
        s.nsolve(p**2 - 2, p, -1)


def test_nsolve_does_not_return_an_imaginary_root_for_a_real_unknown():
    s = sympy_bela
    r = s.Symbol("r", real=True)
    with pytest.raises(ValueError, match="declared assumptions"):
        s.nsolve(r**2 + 1, r, s.I)


@pytest.mark.parametrize("rounded", [False, True])
def test_nsolve_finds_an_integer_root_of_an_equation_with_logarithms(rounded):
    s = sympy_bela
    i = s.Symbol("i", integer=True)
    exact = i * s.log(2) - s.log(8)
    assert int(s.nsolve(exact.evalf() if rounded else exact, i, 2.5)) == 3
    near = s.Rational(1, 10**30)
    if not rounded:
        with pytest.raises(ValueError, match="declared assumptions"):
            s.nsolve(exact + near, i, 2.5)


def test_nsolve_keeps_a_root_at_the_end_of_the_declared_domain():
    s = sympy_bela
    r = s.Symbol("r", nonnegative=True)
    assert abs(s.nsolve(s.sin(r), r, 0.1)) < 1e-15
    assert abs(s.nsolve(r**2, r, 1)) < 1e-6
    real = s.Symbol("t", real=True)
    assert float(s.nsolve(real**3 - 1, real, 1 + s.I)) == 1


def test_nsolve_looks_for_the_root_in_the_given_interval_only():
    s = sympy_bela
    p = s.Symbol("p", positive=True)
    assert abs(s.nsolve(p**2 - 2, p, (1, 2), solver="bisect") - s.sqrt(2)) < 1e-12
    with pytest.raises(ValueError, match="declared assumptions"):
        s.nsolve(p**2 - 2, p, (-2, -1), solver="bisect")
