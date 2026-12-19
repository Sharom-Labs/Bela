"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md): bela gives
SymPy's result or raises its exception, through the catalog runner."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
import sympy_bela.sympy as sympy_bela
from _native_case_types import E, M, P, T
from stored_compare import assert_same_as_sympy, tagged

from just.capi.gen_capi_native_tests import call

CASES = [
    # Unbounded swap recursion of BinaryQuadratic.solve (was a segfault).
    ("diop_solve", [E("sqrt(2 * x) + y")], {}),
    # Poly.degree(x) and transform validate the generator and arity.
    ("inverse_transform_poly", [P("x"), P("x"), E("0")], {}),
    ("inverse_transform_poly", [P("x"), P("oo"), E("x")], {}),
    ("limit_at_inf", [P("x"), P("x"), E("0")], {}),
    # _solve_lin_sys: _vsolve(...)[0] of no solution is an IndexError.
    ("ratsimpmodprime", [E("y**5/t"), [E("x*y**5 - x - y")], E("x"), E("y")], {}),
    # Eq(f(x), f(x)) is true, which has no lhs.
    ("checkodesol", [E("x"), E("f(x)")], {}),
    # The minors of a non-square matrix index past its shape.
    ("det_minor", [M("((Symbol('A', commutative=False), 1), (2, y), (2, y))")], {}),
    ("det_minor", [M("((1, 2), (3, 4), (5, 6))")], {}),
    # Eq(0, 0) is True: pde_separate recurses to SymPy's RecursionError
    # (was a segfault).
    ("pde_separate", [E("0"), E("x"), [E("x"), E("y")]], {}),
    ("pde_separate_add", [E("0"), E("x"), [E("x"), E("y")]], {}),
    ("pde_separate_mul", [E("0"), E("x"), [E("x"), E("y")]], {}),
    # odesimp reads func.args[0] first (was a panic).
    ("odesimp", [E("E"), E("Eq(x, 0)"), E("x"), T("1st_linear")], {}),
    # ode_sol_simplicity reads lhs/rhs of any relational.
    ("ode_sol_simplicity", [E("Lt(0, x)"), E("x")], {}),
    ("ode_sol_simplicity", [E("Eq(f(x), x)"), E("f(x)")], {}),
    # limit_at_inf's lower-degree branch is the int 0; check_necessary_conds
    # returns the falsy operand of its `or`/`and` (SymPy's false).
    ("limit_at_inf", [P("x"), P("x**2"), E("x")], {}),
    ("limit_at_inf", [P("2*x"), P("x + 2"), E("x")], {}),
    ("check_necessary_conds", [E("1"), []], {}),
    ("check_necessary_conds", [1, []], {}),
    ("check_necessary_conds", [E("3/2"), []], {}),
    ("check_necessary_conds", [E("-1"), []], {}),
    ("check_necessary_conds", [E("-2"), [E("2")]], {}),
    ("check_necessary_conds", [E("2"), [3]], {}),
    # Riccati: `return y1` hands back the particular solution as given.
    ("get_gen_sol_from_part_sol", [[0], E("0"), E("x")], {}),
    ("get_gen_sol_from_part_sol", [[1], E("0"), E("x")], {}),
    ("get_gen_sol_from_part_sol", [[E("x")], E("0"), E("x")], {}),
    ("get_gen_sol_from_part_sol", [[2], E("x"), E("x")], {}),
]


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding(op, args, kwargs, stored_sympy_reference):
    # The fuzzer's rendering tells Python ints from SymPy Integers.
    from just.fuzzing._fuzz_table_run import _render

    def outcomes(lib):
        return [
            call(lib, op, args, kwargs),
            call(lib, op, args, kwargs, render=lambda v: _render(v, lib)),
        ]

    assert_same_as_sympy(
        stored_sympy_reference,
        "[call(lib, op, args, kwargs), the same with the fuzzer's typed rendering]",
        {"op": op, "args": tagged(args), "kwargs": tagged(kwargs)},
        outcomes,
    )


def test_dsolve_factorable_without_a_dependent_factor():
    # exp(f(x).diff(x) - x) = 0 has no solution. SymPy 1.14 fails comparing
    # the exponent with 1 (TypeError) and master on str(eq) of an empty loop
    # (UnboundLocalError): SymPy bugs. bela raised a panic; now the
    # factorable hint reports NotImplementedError.
    x = sympy_bela.Symbol("x")
    f = sympy_bela.Function("f")
    with pytest.raises(NotImplementedError):
        sympy_bela.dsolve(sympy_bela.exp(f(x).diff(x) - x))


def test_linsolve_nonfinite_coefficients_follow_master(stored_sympy_reference):
    # docs/known-differences.md (nonfinite coefficient domains): with the
    # adopted EX domain, pinned master's _linsolve; `zoo*x` has no constant
    # term (1.14: nan) and SymPy's sdm_irref order decides the result
    # (1.14 {(nan, nan)}; bela was {(0, 1)}, from neither).
    x, y = sympy_bela.symbols("x y")
    zoo, nan, oo = sympy_bela.zoo, sympy_bela.nan, sympy_bela.oo
    assert sympy_bela.linsolve([zoo * x, x + y - 1], [x, y]) == sympy_bela.FiniteSet((1, nan))
    assert sympy_bela.linsolve([oo * x - 2, x + y - 1], [x, y]) == sympy_bela.FiniteSet((1, nan))
    assert sympy_bela.linsolve([zoo * x], [x, y]) == sympy_bela.FiniteSet((0, y))
    assert sympy_bela.linsolve([zoo * x + 1, y], [x, y]) == sympy_bela.FiniteSet((nan, 0))
    _A, b = sympy_bela.linear_eq_to_matrix([zoo * x, x + y - 1], [x, y])
    assert b == sympy_bela.Matrix([0, 1])

    # Finite systems are unchanged.
    def finite(lib):
        x, y = lib.symbols("x y")
        return str(lib.linsolve([2 * x + y - 1, x - y], [x, y]))

    assert_same_as_sympy(
        stored_sympy_reference,
        "str(linsolve([2*x + y - 1, x - y], [x, y]))",
        {},
        finite,
    )


@pytest.mark.parametrize(
    "var,den,pole",
    [
        # `num1.subs(x, pole)` substitutes the given `x`, which need not be
        # the polys' generator (then nothing is evaluated at it).
        ("E", "x**2", "0"),
        ("Symbol('k')", "x**2", "0"),
        ("Integer(2)", "x**2", "0"),
        ("x", "x**2", "0"),
        ("x", "x**2 - 1", "1"),
    ],
)
def test_pass10_construct_c_case_1_substitutes_the_given_variable(
    var, den, pole, stored_sympy_reference
):
    def run(lib):
        from importlib import import_module

        riccati = import_module(f"{lib.__name__}.solvers.ode.riccati")
        x = lib.Symbol("x")
        ns = vars(lib) | {"x": x}
        num, d = lib.Poly(1, x), lib.Poly(eval(den, ns), x)
        v, p = eval(var, ns), eval(pole, ns)
        return (
            repr(riccati.construct_c_case_1(num, d, v, p)),
            repr(riccati.construct_c(num, d, v, [p], [2])),
        )

    assert_same_as_sympy(
        stored_sympy_reference,
        "(repr(construct_c_case_1(Poly(1, x), Poly(den, x), var, pole)),"
        " repr(construct_c(Poly(1, x), Poly(den, x), var, [pole], [2])))",
        {"var": var, "den": den, "pole": pole},
        run,
    )


@pytest.mark.parametrize("ode", ["Rational(-3, 2)", "x"])
@pytest.mark.parametrize("rhs", ["C1*exp(x)", "C1"])
def test_pass10_odesimp_with_a_constant_ode(ode, rhs, stored_sympy_reference):
    # A constant `ode` makes every symbol of `eq` a constant; `constantsimp`
    # collapses the equation and `eq.rhs` is an AttributeError (was a panic).
    def run(lib):
        from importlib import import_module

        odem = import_module(f"{lib.__name__}.solvers.ode.ode")
        x, C1, f = lib.Symbol("x"), lib.Symbol("C1"), lib.Function("f")
        ns = vars(lib) | {"x": x, "C1": C1}
        try:
            return repr(
                odem.odesimp(
                    eval(ode, ns), lib.Eq(f(x), eval(rhs, ns)), f(x), "1st_linear"
                )
            )
        except Exception as e:  # noqa: BLE001 - the exception is the contract
            return type(e).__name__, str(e)

    assert_same_as_sympy(
        stored_sympy_reference,
        "repr(odesimp(ode, Eq(f(x), rhs), f(x), '1st_linear')) or (exception, message)",
        {"ode": ode, "rhs": rhs},
        run,
    )


def _p11_outcome(lib, src):
    from importlib import import_module

    x, y, n = lib.symbols("x y n")
    simplex = import_module(lib.__name__ + ".solvers.simplex")
    names = vars(lib) | {
        "x": x,
        "y": y,
        "n": n,
        "lpmin": simplex.lpmin,
        "lpmax": simplex.lpmax,
    }
    try:
        r = eval(src, names)
    except Exception as e:  # noqa: BLE001 - the exception type is the contract
        return type(e).__name__, str(e)
    return "ok", lib.srepr(r) if isinstance(r, lib.Basic) else repr(r)


@pytest.mark.parametrize(
    "src",
    [
        # The matrix form solves `solve_lin_sys(*sympy_eqs_to_ring(...))`,
        # not `_linsolve` as the equation list does.
        "linsolve(Matrix([[zoo, 1, 2], [0, 1, 0]]), [x, y])",
        "linsolve(Matrix([[oo, 1, 2], [0, 1, 0]]), [x, y])",
        "linsolve([zoo*x + y - 2, y], [x, y])",
        "linsolve(Matrix([[1, 1, 2], [1, -1, 0]]), [x, y])",
        "linsolve(Matrix([[1, 1, 2], [2, 2, 4]]), [x, y])",
        "linsolve(Matrix([[1, 1, 2], [1, 1, 3]]), [x, y])",
        # `_lp`'s linear_eq_to_matrix raises NonlinearError.
        "lpmin(x*y, [x >= 0, y >= 0])",
        "lpmax(x**2, [x <= 1])",
        "lpmax(x + y, [x <= 1, y <= 2, x >= 0, y >= 0])",
    ],
)
def test_pass11_solver_forms(src, stored_sympy_reference):
    assert_same_as_sympy(
        stored_sympy_reference,
        "('ok', srepr or repr of eval(src)) or (exception, message),"
        " with x, y, n, lpmin, lpmax",
        {"src": src},
        lambda lib: _p11_outcome(lib, src),
    )


def _p12_outcome(lib, src):
    from importlib import import_module

    recurr = import_module(lib.__name__ + ".solvers.recurr")
    n, a, c0, c1 = lib.symbols("n a C0 C1")
    names = vars(lib) | {
        "n": n,
        "a": a,
        "C0": c0,
        "C1": c1,
        "rsolve_poly": recurr.rsolve_poly,
    }
    names["rsolve_ratio"] = recurr.rsolve_ratio
    try:
        r = eval(src, names)
    except Exception as e:  # noqa: BLE001 - the exception type is the contract
        return type(e).__name__, str(e)
    return "ok", lib.srepr(r)


@pytest.mark.parametrize(
    "src",
    [
        # The undetermined-coefficients branch (degree bound <= order) is
        # `y.subs(solve_undetermined_coeffs(E - f, C, n))`, unexpanded; only
        # the other branch expands its terms (was `3*n/2 - EulerGamma*n`).
        "rsolve_poly([-1, 1], digamma(3), n)",
        "rsolve_poly([-a, 1], n, n, symbols=True)",
        "rsolve_ratio([-a, 1], n, n, symbols=True)",
        "rsolve_poly([-1, 1], (a + 1)*(a - 1), n)",
        "rsolve_poly([-1, 1], n**3 + a*n, n)",
    ],
)
def test_pass12_rsolve_poly_forms(src, stored_sympy_reference):
    assert_same_as_sympy(
        stored_sympy_reference,
        "('ok', srepr(eval(src))) or (exception, message),"
        " with n, a, C0, C1, rsolve_poly, rsolve_ratio",
        {"src": src},
        lambda lib: _p12_outcome(lib, src),
    )


@pytest.mark.parametrize(
    "src",
    [
        "rsolve_poly([n, -1, 2], n**2 + a*n, n)",
        "rsolve_poly([-1, n + 1], n**2, n, symbols=True)",
    ],
)
def test_pass12_inconsistent_polynomial_ansatz(src):
    # rsolve-poly-returns-inconsistent-free-ansatz.md: the generic forcing
    # has no polynomial solution, despite the pinned reference's free ansatz.
    assert _p12_outcome(sympy_bela, src) == ("ok", "None")
