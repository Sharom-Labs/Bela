"""Radical covariance solutions use the set's iterator, not args alone."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

SOURCES = [
    # Verified principal-branch discrepancy; see test_solveset_principal_branches.py.
    "solveset(x**Rational(2,3)-1,x,Interval(0,2))",
    "solveset(x**Rational(2,3)-1,x,Interval(2,3))",
]


def outcome(M, operation):
    try:
        return "ok", M.srepr(operation())
    except Exception as error:  # noqa: BLE001 - compare full diagnostics
        return "err", type(error).__name__, str(error), repr(error.args)


@pytest.mark.parametrize("source", SOURCES)
def test_same_as_reference(source):
    def run(M):
        ns = public(M)
        ns.update(
            x=M.Symbol("x"),
            y=M.Symbol("y"),
            p=M.Symbol("p", positive=True),
            r=M.Symbol("r", real=True),
        )
        return outcome(M, lambda: eval(source, ns))

    assert run(sympy_bela) == run(sympy)


def test_root_variable_outside_the_domain():
    # The derivative is 0 where tan(r)**(2/3) = 1/3. SymPy raises TypeError, as
    # it can't decide whether the root variable is in the domain of r.
    r = sympy_bela.Symbol("r", real=True)
    f = sympy_bela.tan(r) ** sympy_bela.Rational(1, 3) - sympy_bela.tan(r)
    domain = sympy_bela.Interval.open(-sympy_bela.pi / 2, sympy_bela.pi / 2)
    expected = sympy_bela.FiniteSet(sympy_bela.atan(sympy_bela.sqrt(3) / 9))
    assert sympy_bela.solveset(f.diff(r), r, domain) == expected


@pytest.mark.parametrize(
    "domain, expected",
    [((None, None), {-8}), ((-10, -5), {-8}), ((0, 10), set())],
)
def test_root_that_is_not_real(domain, expected):
    # cbrt(-8) = 1 + sqrt(3)*I is a root of y**2 - 2*y + 4.
    x = sympy_bela.Symbol("x")
    y = sympy_bela.cbrt(x)
    low, high = domain
    over = sympy_bela.S.Reals if low is None else sympy_bela.Interval(low, high)
    solutions = sympy_bela.solveset(y**2 - 2 * y + 4, x, over)
    assert solutions == sympy_bela.FiniteSet(*expected)


def test_principal_two_thirds_power_has_one_real_root():
    # x**(2/3) is the principal power: at -p**(3/2) it is p*exp(2*I*pi/3), not
    # p, so SymPy's second root is not a solution.
    x = sympy_bela.Symbol("x")
    equation = x ** sympy_bela.Rational(2, 3) - 4
    roots = sympy_bela.solveset(equation, x, sympy_bela.S.Reals)
    assert roots == sympy_bela.FiniteSet(8)
    assert abs(equation.subs(x, -8).n()) > 1


def test_principal_cube_root_of_tan_is_compared_where_it_is_real():
    # tan(r)**(1/3) is not real where tan(r) < 0. SymPy looks for roots there
    # and raises TypeError on them.
    r, x = sympy_bela.Symbol("r", real=True), sympy_bela.Symbol("x")
    condition = sympy_bela.tan(r) ** sympy_bela.Rational(1, 3) <= sympy_bela.tan(r)
    with pytest.raises(NotImplementedError):
        condition.as_set()
    choice = sympy_bela.Piecewise((sympy_bela.Eq(x, 1), condition), (sympy_bela.Eq(x, 2), True))
    assert choice.rewrite(sympy_bela.ITE).args[1:] == (
        sympy_bela.Eq(x, 1),
        sympy_bela.Eq(x, 2),
    )


def test_original_campaign4_piecewise():
    def run(M):
        def construct():
            x, y, z = M.symbols("x y z")
            q = M.Symbol("q", rational=True)
            p = M.Symbol("p", positive=True)
            r = M.Symbol("r", real=True)
            o = M.Symbol("o", odd=True)
            c = M.Symbol("c", complex=True, finite=True)
            k = M.Symbol("k", integer=True)
            condition = M.Eq(
                M.Piecewise(
                    (
                        (p + M.Float("-2.5")) - y,
                        M.Le(M.tan(r) ** M.Rational(1, 3), M.tan(r)),
                    ),
                    (M.exp(o) + (y + z), True),
                ),
                x,
            )
            tail = (
                M.fresnels(x)
                * M.Piecewise((M.Rational(2, 3), M.Le(M.GoldenRatio, p)), (r, True))
                * (r + 1 + 2)
                * M.Mod(M.Float("-2.5", 30) * c * k, M.Rational(1, 2) * 2)
            )
            return M.Piecewise(
                (M.log((q * 10 * x) ** M.Rational(-1, 2)), condition), (tail, True)
            )

        return outcome(M, construct)

    # The condition of the ITE stays as it is; see the test above.
    assert run(sympy)[0:2] == ("err", "TypeError")
    assert run(sympy_bela)[0] == "ok"
