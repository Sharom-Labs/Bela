"""``sympy.solvers.diophantine`` against SymPy: classification, each
equation type's solver, the Pell-equation and sum-of-squares helpers and
the ordered generators (``partition``, ``power_representation``)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    # classification and the driver
    "classify_diop(x**2 + y**2 - x*y + x + 5)",
    "classify_diop(4*x + 6*y - 4)",
    "classify_diop(x*y + z*w + 3)",
    "diophantine(x**2 - 4*x*y + 4*y**2 - 3*x + 7)",
    "diophantine(3*x*y + 34*x - 12*y + 1)",
    "diophantine(x**2 + y**2 - 5, permute=True)",
    "diophantine((x - 1)*(y - 2)*(x - y))",
    "diophantine(x/y - 3)",
    "diophantine(4*x**2 - 9*y**2 - 4*x - 12*y - 3)",
    "diophantine(x**2 + 2*y**2 - 3*z**2)",
    "diophantine(x*y + y*z + z*x)",
    "diophantine(x**2 + y**2 + z**2 + w**2 - 30)",
    "diophantine(x**4 + y**4 + z**4 - 98, permute=True)",
    "diophantine(Eq(x**2, y**2 + 15))",
    "diophantine(x - 3*y + 2, syms=[y, x])",
    "diophantine(2*x + 4*y - 7)",
    # the types' solvers
    "diop_solve(x**2 + y**2 - 2*x - 4*y - 11)",
    "diop_solve(5*x + 3*y - 4*z + 7*w - 2)",
    "diop_solve(x**2 - 2*x*y + y**2 - 3*x + 2)",
    "diop_solve(x**2 - 7*y**2 - 2)",
    "diop_linear(3*x - 6*y + 12*z - 9, None)",
    "diop_quadratic(2*x*y + 3*x - 5*y - 9)",
    "diop_ternary_quadratic(x**2 + 3*y**2 - 7*z**2)",
    "diop_ternary_quadratic(3*x**2 - 2*x*y + 5*y*z - z**2, True)",
    "diop_ternary_quadratic_normal(5*x**2 + 7*y**2 - 3*z**2)",
    "parametrize_ternary_quadratic(x**2 + y**2 - 5*z**2)",
    "diop_general_pythagorean(4*x**2 + 9*y**2 - z**2 + w**2)",
    "diop_general_sum_of_squares(x**2 + y**2 + z**2 + w**2 - 50, 4)",
    "diop_general_sum_of_even_powers(x**4 + y**4 + z**4 - 2673, 3)",
    "transformation_to_DN(x**2 - 3*x*y + 5*y**2 - 7*x + 1)",
    "find_DN(x**2 - 3*x*y - 5*y**2 - 7*x + 1)",
    "transformation_to_normal(x**2 + 3*y**2 + z**2 - 13*x*y - 16*y*z + 12*x*z)",
    "BinaryQuadratic(3*x*y + 3*y**2 - 6*x).solve(parameters=[t, u])",
    "Linear(4*x + 3*y - 4*z + 5).parameters",
    # the number-theoretic helpers
    "diop_DN(157, 12)",
    "diop_DN(4, 45)",
    "cornacchia(1, 3, 52)",
    "ldescent(41, -113)",
    "descent(91, -3)",
    "sqf_normal(2*3**2*5, 2*5*11, 2*7**2*11, steps=True)",
    "square_factor(2**5*3**3*7)",
    "prime_as_sum_of_two_squares(1000033)",
    "sum_of_three_squares(10**20 + 7)",
    "sum_of_four_squares(123456789)",
    "list(partition(7, 3, True))",
    "list(partition(6))",
    "list(power_representation(1729, 3, 2))",
    "list(sum_of_squares(50, 3, True))",
    "list(power_representation(-27, 3, 2, True))",
    "_remove_gcd(6*x**2, 9*y, Rational(3))",
    "diop_DN(-1, 5*13*17)",
    "diop_DN(-2, 9*11*17)",
    # errors
    "diophantine(sin(x))",
    "classify_diop(x**3*y + 1)",
    "descent(-1, -3)",
    "list(power_representation(4, 0, 2))",
]


def run(M, src):
    from importlib import import_module

    D = import_module(M.__name__ + ".solvers.diophantine.diophantine")
    ns = public(D, "__")
    ns.update({k: getattr(M, k) for k in ("Eq", "sin", "Rational")})
    ns.update(zip("xyzwtu", M.symbols("x y z w t u", integer=True), strict=True))
    try:
        v = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    if isinstance(v, set):
        return sorted(str(i) for i in v)
    return str(v)


@pytest.mark.parametrize("src", CASES)
def test_diophantine(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize(
    "source", ["x-2", "x+y-3", "x*y-6", "x**2+y**2-5", "x**2-y**2-1"]
)
@pytest.mark.parametrize("dictionary", [False, True])
def test_diophantine_coefficients_and_default_factory(source, dictionary):
    import importlib
    from collections import defaultdict

    def classify_diop(lib):
        home = importlib.import_module(
            f"{lib.__name__}.solvers.diophantine.diophantine"
        )
        return home.classify_diop

    expected = classify_diop(sympy)(sympy.sympify(source), dictionary)
    actual = classify_diop(sympy_bela)(sympy_bela.sympify(source), dictionary)
    assert str(actual) == str(expected)
    assert all(isinstance(v, sympy_bela.Integer) for v in actual[1].values())
    if not dictionary:
        assert isinstance(actual[1], defaultdict)
        assert actual[1].default_factory is int
        assert actual[1][sympy_bela.Symbol("absent")] == 0
