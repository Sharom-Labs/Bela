"""pdsolve for linear and quasilinear equations of the first order."""

import pytest
import sympy_bela.sympy as s
from pde_checking import U, W, a, b, c, check, f, g, k, residuals, u, x, y, z
from sympy_bela.sympy.core.function import AppliedUndef


@pytest.mark.parametrize(
    "equation",
    [
        y * U.diff(x) - x * U.diff(y) - U,
        y * U.diff(x) + x * U.diff(y) - x**2 * U,
        y * U.diff(x) + U.diff(y) - x,
        y**2 * U.diff(x) - x * y * U.diff(y) - x * (U - 2 * y),
    ],
)
def test_wrong_branch_is_not_returned(equation):
    """Once the answers had sqrt(y**2) and held on one side of zero at most."""
    (solution,) = check(equation)
    assert len(solution.rhs.atoms(AppliedUndef)) == 1


TURN = y * U.diff(x) - x * U.diff(y) - U
VARIABLE = "1st_linear_variable_coeff"


def test_a_wrong_answer_of_a_named_hint_is_refused():
    with pytest.raises(NotImplementedError, match=f"{VARIABLE}.*without a hint"):
        s.pdsolve(TURN, hint=VARIABLE)


@pytest.mark.parametrize(
    "equation",
    [
        # The answer was nan for every a but 0.
        U.diff(x) + (a * y + b * x**k) * U.diff(y),
        # This raised IndexError.
        f(x) * U.diff(x) + g(y) * U.diff(y),
    ],
)
def test_a_named_hint_without_an_answer_is_not_implemented(equation):
    with pytest.raises(NotImplementedError):
        s.pdsolve(equation, hint=VARIABLE)
    assert isinstance(s.pdsolve(equation, hint="all")[VARIABLE], NotImplementedError)
    assert s.pdsolve(equation).lhs == U


def test_a_power_of_the_variable_in_the_coefficient():
    equation = U.diff(x) + (a * y + b * y**k) * U.diff(y)
    values = {a: s.Rational(3, 2), b: s.Rational(2, 3), k: 3}
    for solution in (s.pdsolve(equation), s.pdsolve(equation, hint=VARIABLE)):
        given = [e.subs(values).doit() for e in (equation, solution)]
        assert max(map(abs, residuals(*given, U))) < 1e-8


@pytest.mark.parametrize("hint", ["all", "all_Integral"])
def test_a_wrong_answer_among_all_is_an_error_entry(hint):
    found = s.pdsolve(TURN, hint=hint)
    assert (found["order"], found["default"]) == (1, VARIABLE)
    assert isinstance(found[VARIABLE], NotImplementedError)


@pytest.mark.parametrize(
    ("hint", "equation", "form"),
    [
        (
            "1st_linear_constant_coeff_homogeneous",
            2 * U.diff(x) + 3 * U.diff(y),
            "F(3*x - 2*y)",
        ),
        (
            "1st_linear_constant_coeff",
            U.diff(x) + U.diff(y) - x - 3 * y,
            "x*y + y**2 + F(x - y)",
        ),
        ("1st_linear_constant_coeff_Integral", U.diff(x) + U.diff(y) - x - 3 * y, None),
        (
            VARIABLE,
            x * U.diff(x) + y * U.diff(y) - 3 * U - x * y,
            "x*(x**2*F(y/x) - y)",
        ),
    ],
)
def test_a_right_answer_of_a_named_hint_stays(hint, equation, form):
    solution = s.pdsolve(equation, hint=hint)
    everything = "all_Integral" if hint.endswith("Integral") else "all"
    assert s.pdsolve(equation, hint=everything)[hint] == solution
    if form is None:
        assert solution.has(s.Integral)
        solution = solution.doit()
    else:
        assert str(solution.rhs) == form
    assert max(map(abs, residuals(equation, solution, U))) < 1e-8


@pytest.mark.parametrize(
    "equation",
    [
        U.diff(x) + U * U.diff(y),
        U.diff(y) + U * U.diff(x) - 1,
        x * U.diff(x) + y * U.diff(y) - U**2,
        (y + U) * U.diff(x) + (U + x) * U.diff(y) - x - y,
        U * (x * U.diff(x) - y * U.diff(y)) - y**2 + x**2,
        U.diff(x) + f(U) * U.diff(y),
    ],
)
def test_quasilinear(equation):
    for solution in check(equation):
        assert solution.atoms(AppliedUndef) - {U}


@pytest.mark.parametrize(
    "equation",
    [
        W.diff(x) + W.diff(y) + W.diff(z),
        W.diff(x) + x * W.diff(y) + y * W.diff(z),
        x * W.diff(x) + 2 * y * W.diff(y) + 3 * z * W.diff(z) - 4 * W,
        (y - z) * W.diff(x) + (z - x) * W.diff(y) + (x - y) * W.diff(z),
        W.diff(x) + f(x) * W.diff(y) + g(x) * W.diff(z),
        a * x * W.diff(x) + b * y * W.diff(y) + c * z * W.diff(z) - k * W,
    ],
)
def test_three_variables(equation):
    (solution,) = check(equation, W)
    (arbitrary,) = [
        h for h in solution.rhs.atoms(AppliedUndef) if h.func not in (u, f, g)
    ]
    assert len(arbitrary.args) == 2


def test_both_signs_of_a_root():
    first, second = check(U * (U.diff(x) + U.diff(y)) - 1)
    assert s.simplify(first.rhs + second.rhs) == 0


def test_a_root_of_the_unknown():
    """The square of (x + F)/2 is a solution only where x + F >= 0."""
    (solution,) = check(U.diff(x) + U.diff(y) - s.sqrt(U))
    assert solution.lhs.has(s.sqrt(U)) or solution.rhs.has(s.sqrt(U))


@pytest.mark.slow
def test_powers_with_given_functions():
    equation = U.diff(x) + (f(x) * y + g(x) * y**k) * U.diff(y)
    concrete = {f: s.Lambda(x, 1 / x), g: s.Lambda(x, x), k: 3}
    solution = s.pdsolve(equation)
    given = [e.subs(concrete).doit() for e in (equation, solution)]
    assert max(map(abs, residuals(*given, U))) < 1e-8


@pytest.mark.slow
def test_long_work_in_sympys_method_is_given_up():
    n = s.Symbol("n")
    check(U.diff(x) + a * U.diff(y) - U - s.sin(b * x))
    check((U.diff(x) + a * s.cos(k * x) * s.cos(n * y) * U.diff(y)).subs(n, 2))


def test_sympys_form_stays():
    F = s.Function("F")
    assert s.pdsolve(2 * U.diff(x) + 3 * U.diff(y)) == s.Eq(U, F(3 * x - 2 * y))
    assert s.pdsolve(x * U.diff(x) + y * U.diff(y)) == s.Eq(U, F(y / x))


@pytest.mark.parametrize(
    ("equation", "data"),
    [
        (U.diff(x) + U.diff(y), {u(x, 0): s.sin(x)}),
        (U.diff(x) + 2 * U.diff(y) - U, {u(x, 0): x**2}),
        (x * U.diff(x) + y * U.diff(y) - 2 * U, {u(x, 1): x + 1}),
        (U.diff(y) + U * U.diff(x), {u(x, 0): x}),
        (U.diff(x) + U.diff(y) - x, {u(x, 2 * x): x**2}),
    ],
)
def test_initial_data(equation, data):
    solution = s.pdsolve(equation, ics=data)
    assert not solution.rhs.atoms(AppliedUndef)
    assert max(map(abs, residuals(equation, solution, U))) < 1e-8
    ((place, value),) = data.items()
    names = dict(zip((x, y), place.args))
    assert s.simplify(solution.rhs.subs(names, simultaneous=True) - value) == 0


def test_initial_data_that_cannot_be_met_is_refused():
    # The line is a characteristic: the values on it are not free.
    with pytest.raises(NotImplementedError):
        s.pdsolve(U.diff(x) + U.diff(y), ics={u(x, x): x})
    with pytest.raises(ValueError):
        s.pdsolve(U.diff(x) + U.diff(y), ics={u(0, 0): 1})
