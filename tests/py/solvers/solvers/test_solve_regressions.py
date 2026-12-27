"""``solve`` results that used to differ from SymPy: a Lambert solution
found through ``_tsolve``'s ``force`` step (with the ``rhs, lhs`` the
Lambert step reassigned, and ``return _tsolve(...)`` of ``None`` ending the
search), floats restored inside a ``Piecewise`` (``nfloat`` of its
``ExprCondPair``s), matrices of symbolic shape, ``unrad(_reverse=True)``
and ``solve_linear`` with trivial integrals: against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from relational_display import assert_relational_display
from support.adoptions.solver_kernel_adoptions import solver_kernel_expected

CASES = [
    # Factorization must retain bare -oo, not merge it with an oo factor.
    'solve(-oo*(Symbol("w",nonzero=True)-1)+x,x)',
    'solve(oo*(Symbol("w",nonzero=True)-1)+x,x)',
    'solve(-oo*(Symbol("w",nonzero=True)-2)+x,x)',
    # Float rationalization follows simultaneous substitution's dispatch.
    'solve(Mod(2*x+1,Float("1e-20")),x)',
    'solve(Mod(3*x+1,Float("1e-20")),x)',
    'solve(Mod(2*x+1,Float("0.125")),x)',
    "solve(3*x + 5 + 2**(-5*x + 3), x)",
    "solve(x + 2**x, x)",
    "solve(2**x + 3*x - 4, x)",
    "solve(x*exp(x) - 1, x)",
    "solve(Piecewise((0.5, x < 0.25), (x, True)) - y, y)",
    "nfloat(Piecewise((0, x < Rational(1, 10)), (x, True)))",
    "nfloat(Tuple(0, Rational(1, 2)))",
    "solve(MatrixSymbol('A', n, n)*MatrixSymbol('X', n, 1), MatrixSymbol('X', n, 1))",
    "solve(Matrix([x - 1, y - 2]), [x, y])",
    "unrad(sqrt(x + root(x + 1, 2)) - root(x + 1, 3) - 2, _reverse=True)",
    "unrad(sqrt(x + root(x + 1, 2)) - root(x + 1, 3) - 2)",
    "solve_linear(x + Integral(2, y), symbols=[x])",
    # Poly(f_num, gen, composite=True) in _solve
    "solve(S('-x + (7*y/8 - (27*x/2 + 27*sqrt(x**2)/2)**(1/3)/3)**3 - 1'), y)",
    # erf and its relatives invert as f.inverse()
    "solve(erf(x) - y, x), solve(erfcinv(x) - y, x)",
    "solveset((2*x*(y - n) - y*erf(y - n) - y + n*erf(y - n) + n)**2, y)",
    # a Sum's bound variable is not a generator
    "reduce_inequalities(0 <= x + Sum(Function('f')(x), (x, 1, 3)) + y**2, [x])",
    "nfloat(3*x**2 + exp(2*x)*x**3 + (x**2 + 1)**3, exponent=True)",
    "srepr(nfloat(x*Max(0, y) + cos(x**2)))",
    # Min/Max are Functions: not masked off as non-invertible
    "solve(Max(x, 1), x)",
    "solve(floor(Max(0, x)), x)",
    "solve(Max(x, 1) - 2, x)",
    # a Float zero is zero; (oo or zoo)/x is never 0
    "solveset(Float('-0.0'), x), solveset(Float(0.0), x)",
    "solveset(acoth(airyai(x)), x), solveset(airyai(x) + zoo, x)",
    "Eq(x + zoo, 0), Eq(sin(x) + oo, 0)",
    # exp_polar.inverse() is log
    "solve(exp_polar(x), x), solve(exp_polar(x) - y, x), solveset(exp_polar(x) - y, x)",
    # a Piecewise condition that becomes Integer 0 is `== False`
    "solve(Piecewise((x, x), (1, True)), x)",
    # as_dummy rebuilds with evaluation, so the solveset Dummy maps back
    "solveset(1/x + cos(2*x - 2), x)",
    # as_content_primitive() clears by default
    "solveset(x*y + S.Half + n, x)",
    # _solve's Poly(f_num) expands once: exp(z*log((p*y)**(r/3))) is one
    # generator, not exp(r*z*log(p)/3) and exp(z*log(y**(r/3)))
    "solve(3 - ((y*Symbol('p', positive=True))**(Symbol('r', real=True)/3))**z, z)",
    "solve(3 - ((y*Symbol('p', positive=True))**(Symbol('r', real=True)/3))**(1/x), x)",
    "solve(exp(z*log((Symbol('p', positive=True)*y)**(Symbol('r', real=True)/3))) - x, z, simplify=False)",
    (
        "solve(Float('3.14159', 5) - root((y*Symbol('p', positive=True))**(Rational(7, 3)*Symbol('r', real=True)),"
        " exp(Symbol('k', integer=True)/x)), x)"
    ),
    "solve(exp(z*(x + log(Symbol('p', positive=True)*2))) - 5, z)",
    # polynomial systems: Polys with extension=True; two keep (unified)
    # algebraic domains in solve_poly_system, more are rebuilt
    "solve([(x - 3)**2 + (y - sqrt(5))**2 - 25, (x - 4)**2 + (y - sqrt(7))**2 - 36], [x, y])",
    "solve([x**2 + sqrt(2)*y - 1, y**2 - sqrt(3)*x], [x, y])",
    "solve([x**2 - sqrt(2)*y, y - sqrt(3)*z, z**2 - x], [x, y, z])",
    "solve([x**2 + sqrt(2)*y*z - 1, y - sqrt(3)], [x, y, z])",
]


def run(M, src, fiber=None):
    from importlib import import_module

    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        n=M.Symbol("n"),
        z=M.Symbol("z"),
        unrad=import_module(M.__name__ + ".solvers.solvers").unrad,
    )
    try:
        v = eval(src, ns)
        if fiber is not None:
            for key, value in fiber.items():
                v = v.subs(ns[key], value)
        return str(v)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_solve_regressions(src):
    reference = run(sympy, src)
    if src == "solveset(x*y + S.Half + n, x)":
        # Check both zero-coefficient fibers and the regular root.
        assert reference == "{-(2*n + 1)/(2*y)}"
        assert run(sympy_bela, src, {"y": 0, "n": -sympy_bela.S.Half}) == "Complexes"
        assert run(sympy_bela, src, {"y": 0, "n": 0}) == "EmptySet"
        assert run(sympy_bela, src, {"y": 2, "n": 0}) == "{-1/4}"
        return
    expected = solver_kernel_expected(("regressions", src), reference)
    assert_relational_display(run(sympy_bela, src), expected)


@pytest.mark.timeout(3)
@pytest.mark.parametrize("shift", [2, -1])
def test_equal_frequency_product_solves_without_quartic_radicals(shift):
    s = sympy_bela
    x = s.Symbol("x")
    residual = s.sin(x + shift) * s.cos(x) - 3
    roots = s.solve(residual, x)
    # Two in each period of sin(2*x + shift), over one period of the factors.
    assert len(roots) == 4
    for root in roots:
        assert abs(complex(residual.subs(x, root).evalf(25))) < 1e-13


@pytest.mark.timeout(3)
def test_mixed_radical_trig_solver_does_not_hang_on_candidates():
    s = sympy_bela
    x = s.Symbol("x")
    residual = x ** s.Rational(1, 3) + s.sqrt(x + 1) + s.cos(x)
    try:
        roots = s.solve(residual, x)
    except NotImplementedError:
        return
    # There are complex roots, e.g. near 2.91569 + 1.95972j.
    assert roots
    for root in roots:
        assert abs(complex(residual.subs(x, root).evalf(25))) < 1e-13


@pytest.mark.timeout(3)
@pytest.mark.parametrize(
    "left,right,value,count",
    [
        (lambda s, u: s.sin(u), lambda s, u: s.cos(u), (1, 4), 2),
        (lambda s, u: s.sin(u) ** 2, lambda s, u: s.cos(u) ** 2, (1, 8), 4),
        (lambda s, u: s.sin(3 * u), lambda s, u: s.cos(3 * u + 1), (-1, 3), 2),
    ],
)
def test_a_product_of_harmonics_keeps_its_roots_over_the_whole_period(
    left, right, value, count
):
    # sin(u)*cos(u) = sin(2*u)/2 has half the period of its factors. A symbol
    # that is negative must not lose the roots which one period of sin(2*u)
    # happens not to have.
    s = sympy_bela
    for sign in ("negative", "positive"):
        u = s.Symbol("u", **{sign: True})
        residual = left(s, u) * right(s, u) - s.Rational(*value)
        roots = s.solve(residual, u)
        assert len(roots) == count
        for root in roots:
            assert abs(complex(residual.subs(u, root).evalf(25))) < 1e-13


@pytest.mark.timeout(3)
def test_a_denominator_excludes_only_its_own_roots_of_a_product_of_harmonics():
    s = sympy_bela
    x = s.Symbol("x")
    c = s.cos
    poles = (c(x) - c(s.pi / 12)) * (c(x) - c(5 * s.pi / 12))
    equation = (s.sin(x) * c(x) - s.Rational(1, 4)) / poles
    assert set(s.solve(equation, x)) == {-11 * s.pi / 12, -7 * s.pi / 12}


@pytest.mark.parametrize(
    "source,value",
    [
        ("sin(x) + sin(2*x) - 1", 0.355235),
        ("x**5 + sqrt(x) - 1", 0.697357),
        ("x**4 - x + sqrt(x) - 1", 1),
    ],
)
def test_solve_checks_candidates_with_large_radicals(source, value):
    s = sympy_bela
    x = s.Symbol("x")
    equation = s.sympify(source, locals={"x": x})
    roots = [complex(root.evalf()) for root in s.solve(equation, x)]
    assert any(abs(root - value) < 1e-4 for root in roots)
    f = s.lambdify(x, equation, "mpmath")
    assert all(abs(f(root)) < 1e-9 for root in roots)
