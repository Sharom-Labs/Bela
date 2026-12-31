"""The inequality solvers (``sympy.solvers.inequalities``), ``Piecewise``'s
set-based methods and the ``simplify`` of univariate conditions, against
SymPy."""

import pytest
import sympy
import sympy.solvers.inequalities as sympy_ineq
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.solvers.inequalities as bela_ineq
from inequality_display import display_expected
from module_namespace import public

CASES = [
    "reduce_inequalities(x**8 + x - 9 >= 0)",
    # solve_poly_inequality
    "psolve(Poly(x, x, domain='ZZ'), '==')",
    "psolve(Poly(x**2 - 1, x, domain='ZZ'), '!=')",
    "psolve(Poly(x**2 - 1, x, domain='ZZ'), '==')",
    "psolve(Poly(x**2 - 1, x), '<')",
    "psolve(Poly(x**2 - 1, x), '<=')",
    "psolve(Poly(x**2 - 1, x), '>')",
    "psolve(Poly(x**2 - 1, x), '>=')",
    "psolve(Poly((x - 1)**2*(x + 2), x), '>=')",
    "psolve(Poly((x - 1)**2*(x + 2), x), '>')",
    "psolve(Poly((x - 1)**2*(x + 2), x), '<')",
    "psolve(Poly((x - 1)**2*(x + 2), x), '<=')",
    "psolve(Poly(-(x - 1)**2*(x + 2)**3, x), '<=')",
    "psolve(Poly(x**4 - 2, x), '<')",
    "psolve(Poly(2*x**4 - 3, x), '>=')",
    "psolve(Poly(x**3 - 2, x), '>=')",
    "psolve(Poly(x**2 + 1, x), '>')",
    "psolve(Poly(x**2 + 1, x), '<')",
    "psolve(Poly(x**4 + x + 1, x), '<')",
    "psolve(Poly(x**3 - 2*x - 1, x), '>')",
    "psolve(Poly(x/2 - Rational(1, 3), x), '>')",
    "psolve(Poly(x**2 - 1, x), 'foo')",
    "psolve(x**2 - 1, '<')",
    "solve_poly_inequalities(((Poly(x**2 - 3), '>'), (Poly(-x**2 + 1), '>')))",
    # solve_rational_inequalities
    (
        "solve_rational_inequalities([[((Poly(-x + 1), Poly(1, x)), '>='),"
        " ((Poly(-x + 1), Poly(1, x)), '<=')]])"
    ),
    (
        "solve_rational_inequalities([[((Poly(x), Poly(1, x)), '!='),"
        " ((Poly(-x + 1), Poly(1, x)), '>=')]])"
    ),
    "solve_rational_inequalities([[((Poly(x - 1), Poly(x + 2)), '>')]])",
    (
        "solve_rational_inequalities([[((Poly(x - 1), Poly(x + 2)), '<=')],"
        " [((Poly(x - 5), Poly(1, x)), '>')]])"
    ),
    # reduce_rational_inequalities
    "reduce_rational_inequalities([[Eq(x**2, 1)]], x)",
    "reduce_rational_inequalities([[Le(x**2, 1)]], x)",
    "reduce_rational_inequalities([[Ge(x**2, 1)]], x)",
    "reduce_rational_inequalities([[Gt(x**2, 1)]], x)",
    "reduce_rational_inequalities([[Ne(x**2, 1)]], x)",
    "reduce_rational_inequalities([[Eq(x**2, 1.0)]], x)",
    "reduce_rational_inequalities([[Ge(x**2, 1.0)]], x)",
    "reduce_rational_inequalities([[Ne(x**2, 1.0)]], x)",
    (),
    "reduce_rational_inequalities([[xr**2 <= 0]], xr)",
    "reduce_rational_inequalities([[xr + 2 > 0]], xr)",
    "reduce_rational_inequalities([[(xr + 2, '>')]], xr)",
    "reduce_rational_inequalities([[xr + 2]], xr)",
    "reduce_rational_inequalities([[y + 2 > 0]], y)",
    "reduce_rational_inequalities([[True, x > 1]], x)",
    "reduce_rational_inequalities([[False, x > 1]], x)",
    "reduce_rational_inequalities([[x > 1], [x < -1]], x)",
    "reduce_rational_inequalities([[sin(x) > 0]], x)",
    "reduce_rational_inequalities([[sqrt(2)*x > 1]], x)",
    "reduce_rational_inequalities([[x**2 > y]], x)",
    # reduce_abs_inequality
    "reduce_abs_inequality(Abs(xr - 5) - 3, '<', xr)",
    "reduce_abs_inequality(Abs(xr + 2)*3 - 13, '<', xr)",
    "reduce_abs_inequalities([(Abs(3*xe - 5) - 7, '<'), (Abs(xe + 25) - 13, '>')], xe)",
    "reduce_abs_inequalities([(Abs(xe - 4) + Abs(3*xe - 5) - 7, '<')], xe)",
    "reduce_abs_inequality(1 - x - abs(1 - x), '<', x)",
    "reduce_abs_inequality(-3 + 1/abs(1 - 1/sqrt(x)), '<', x)",
    "reduce_abs_inequality(Abs(x)**2 - 4, '>=', x)",
    "reduce_abs_inequality(Abs(x - 1) - 2, '==', x)",
    "reduce_abs_inequality(Abs(x - 1) - 2, '!=', x)",
    "reduce_abs_inequality(Abs(nr - 5) - 3, '<', nr)",
    # reduce_inequalities
    "reduce_inequalities(abs(x - 5) < 3)",
    "reduce_inequalities(abs(x - 5) < 3, x)",
    "reduce_inequalities(abs(nr - 5) < 3)",
    "reduce_inequalities(Ge(x**2*y + y, 1))",
    "reduce_inequalities(-3*x**2/2 - x*Rational(45, 4) + Rational(33, 2) > 0)",
    "reduce_inequalities(sqrt((-x + 1)**2) < 1)",
    "reduce_inequalities(1 - x - sqrt((1 - x)**2) < 0)",
    "reduce_inequalities(pi < abs(x))",
    "reduce_inequalities(pi/Abs(x) <= 1)",
    "reduce_inequalities(1/x > 0)",
    "reduce_inequalities(x/(x - 1) <= 2)",
    "reduce_inequalities([x > 1, x < 3])",
    "reduce_inequalities([x > 1, y < 3])",
    "reduce_inequalities([x**2 > 4, x < 3])",
    "reduce_inequalities(x*p > 2, x)",
    "reduce_inequalities(x*y > 2, x)",
    "reduce_inequalities(2*x - 3 > x + 4)",
    "reduce_inequalities(1 < 2)",
    "reduce_inequalities(y < y + 1)",
    "reduce_inequalities(x**2 + 1 < 0)",
    "reduce_inequalities(x**3 - 3*x**2 + 2*x > 0)",
    "reduce_inequalities((x - 1)*(x + 2)/(x - 3) > 0)",
    "reduce_inequalities(x < 2.5)",
    "reduce_inequalities(x**2 < 2.5)",
    "reduce_inequalities(Eq(x**2, 4))",
    "reduce_inequalities(Ne(x**2, 4))",
    # solve_univariate_inequality
    "isolve((x - 1)/((x - 1)*(x - 2)).expand() <= 0, x)",
    "isolve(Abs(x) <= n, x, relational=False)",
    "isolve(n/c1 < 0, c1)",
    "isolve(nn/c1 > -2, c1)",
    "isolve(nn/c1 < 0, c1)",
    "isolve(nn/c1 > 0, c1)",
    "isolve(x**2 < cos(1)**2 + sin(1)**2 - 1, x)",
    "isolve(1/(x - y) < 2, x)",
    "isolve(1/(x - y) < 0, x)",
    "isolve(x - I < 0, x)",
    "isolve(x**2 + x - x*(x + 1) < 0, x, relational=False)",
    "isolve(x**2 + x - x*(x + 1) <= 0, x, relational=False)",
    "isolve(x**2 >= 4, x, False, Interval(0, oo))",
    "isolve(x + 2 < 0, x, domain=Interval(-5, 5))",
    "isolve(x**2 - 1 > 0, x, domain=Interval(-3, 2, True, False))",
    "isolve(x**2 - 1 > 0, x, domain=Interval(-oo, oo))",
    "isolve(x**2 - 1 > 0, x, domain=S.Complexes)",
    "isolve(Abs(x - 1) < 2, x)",
    "isolve(x/(x**2 + 1) > 0, x, relational=False)",
    "isolve(Eq(x**2, 4), x)",
    "isolve(Ne(x**2, 4), x)",
    "isolve(x**2 - 2*x - 1 > 0, x)",
    "isolve(x**2 < 2, x, continuous=True)",
    "isolve(True, x)",
    "isolve(S.false, x, relational=False)",
    "isolve(nr > 0, nr)",
    "isolve(xr**2 > 1, xr)",
    # _solve_inequality and _pt
    "[_solve_inequality(op(x, 1), x).lhs == x for op in (Gt, Lt, Le, Ge, Eq, Ne)]",
    "[_solve_inequality(op(S.One, x), x).lhs == x for op in (Gt, Lt, Le, Ge, Eq, Ne)]",
    "_solve_inequality(Eq(S.One, y), x)",
    (
        "[_solve_inequality(2*fx - c > 0, x, linear=True) for fx in"
        " (x**2, exp(x), sin(x) + cos(x), x*(1 + x)) for c in (0, 1)]"
    ),
    "_solve_inequality(x*nz <= 1, x)",
    "_solve_inequality(p/x > 1, x)",
    "_solve_inequality(p/x > 1, x, linear=True)",
    "_solve_inequality(x*p <= 1, x)",
    "_solve_inequality(Eq(1 - x, x*(1/x - 1)), x)",
    "_solve_inequality(x < x*(2/x - 1), x)",
    "_solve_inequality(x - 2 < 0, x)",
    "_solve_inequality(-x - 6 < x, x)",
    "_solve_inequality(x**2 + 4 < 0, x)",
    "_solve_inequality(x**2 - 4 < 0, x)",
    "_solve_inequality(x**2 - 4 < 0, x, linear=True)",
    "_solve_inequality(x*y < 1, x)",
    "_solve_inequality(Abs(x) < 1, x)",
    "(_pt(S.One, oo), _pt(oo, S.One))",
    "(_pt(S.One, -oo), _pt(-oo, S.One))",
    "(_pt(S.NegativeOne, oo), _pt(oo, S.NegativeOne))",
    "(_pt(S.NegativeOne, -oo), _pt(-oo, S.NegativeOne))",
    "(_pt(x, oo), _pt(oo, x))",
    "(_pt(x, -oo), _pt(-oo, x))",
    "_pt(Dummy('i', infinite=True), S.One)",
    # Piecewise.as_expr_set_pairs and piecewise_exclusive
    "Piecewise((1, x < 2), (2, (x > 0) & (x < 4)), (3, True)).as_expr_set_pairs()",
    "Piecewise((1, x < 2), (2, (x > 0) & (x < 4)), (3, True)).as_expr_set_pairs(Interval(0, 3))",
    "Piecewise((1, x > 0), (2, True)).as_expr_set_pairs()",
    "Piecewise((1, x**2 > 1), (2, True)).as_expr_set_pairs()",
    "Piecewise((x, x < y), (2, True)).as_expr_set_pairs()",
    "Piecewise((1, x > 0), (2, True)).as_expr_set_pairs(S.Complexes)",
    "Piecewise((1, Eq(x, 0)), (2, True)).as_expr_set_pairs(S.Complexes)",
    "piecewise_exclusive(Piecewise((0, x < 0), (S.Half, x <= 0), (1, True)))",
    "piecewise_exclusive(Piecewise((2, x > 1)))",
    "piecewise_exclusive(Piecewise((2, x > 1)), skip_nan=True)",
    "piecewise_exclusive(Piecewise((1, x < 0), (2, x < 1), (3, True)))",
    "piecewise_exclusive(Piecewise((1, x < 0), (2, x < 1)))",
    "piecewise_exclusive(1 + Piecewise((1, x < 0), (2, True)))",
    "piecewise_exclusive(1 + Piecewise((1, x < 0), (2, True)), deep=False)",
    "piecewise_exclusive(Piecewise((1, x < 0), (2, True)), deep=False)",
    "piecewise_exclusive(x)",
    "piecewise_exclusive(Piecewise((1, (x > 0) & (x < 2)), (2, x > 1), (3, True)))",
    # simplify of univariate conditions
    "simplify((x > 1) & (x < 3))",
    "simplify(Or(x > 1, x < -1))",
    "simplify(And(x > 1, x > 2))",
    "simplify(Or(x > 1, x > 2))",
    "simplify(And(x < 1, x > 2))",
    "simplify(Or(x < 1, x >= 1))",
    "simplify(And(x**2 > 1, x < 3))",
    "simplify(And(x >= 0, x <= 0))",
    "simplify(Or(x <= 0, x > 0))",
    "simplify(And(x > 0, Not(x > 1)))",
    "simplify(And(Or(x < 1, x > 2), x < 3))",
    "simplify(And(x > 1, x < 3, x > 2))",
    "simplify(Not(And(x > 1, x < 3)))",
    "simplify(And(x > 1, Ne(x, 2)))",
    "simplify(And(x > 1, y > 2))",
    "simplify(Or(And(x > 1, x < 2), And(x > 3, x < 4)))",
    "simplify(And(x > 1, x < 2) | (x > 3))",
    # simplify of Piecewise with univariate conditions
    "simplify(Piecewise((x, x > 1), (0, True)))",
    "simplify(Piecewise((1, x < 0), (2, x < 1), (3, True)))",
    "simplify(Piecewise((1, x < 0), (2, x < 0), (3, True)))",
    "simplify(Piecewise((1, x < 0), (2, (x > -1) & (x < 1)), (3, True)))",
    "simplify(Piecewise((1, x < 1), (2, x > 0)))",
    "simplify(Piecewise((x, (x > 1) & (x < 3)), (0, True)))",
    "simplify(Piecewise((x, x**2 > 1), (0, True)))",
    "simplify(Piecewise((1, x > 2), (2, x > 1), (3, x > 0), (4, True)))",
    "simplify(Piecewise((1, x >= 2), (2, x <= 1)))",
    "simplify(Piecewise((x + x, x > 0), (2*x, x < 0)))",
    "simplify(Piecewise((1, Or(x < 0, x > 2)), (0, True)))",
    "simplify(Piecewise((1, Ne(x, 1)), (0, True)))",
    "simplify(Or(xr < 1, xr > -1))",
    "simplify(Or(xr < 1, xr >= 1))",
    "simplify(And(xr < 1, xr >= 1))",
    "simplify(Or(xr <= 1, xr >= 1))",
    "simplify((x > 3) | (x < 0) | ((x > 0) & (x < 3)))",
    "simplify(And(x > 0, x**2 < 4))",
    "simplify(Or(x**2 < 1, x > 5))",
    "simplify(And(1/x > 1, x < 3))",
    "simplify(And(x > 1, x < oo))",
    "simplify(Or(x >= 2, x <= -2))",
    "simplify(Not(x > 2))",
    "simplify(And(Abs(x) < 2, x > 0))",
    "And(x > 1, x < 3).simplify()",
    (
        "Piecewise((nan, x <= 0), (0, (x >= 0) & (L > x) & (L - x <= 0)),"
        " (x - L/2, (L > x) & (L - x <= 0)), (L/2 - x, (x >= 0) & (L > x)),"
        " (0, L > x), (nan, True)).simplify()"
    ),
    (
        "Piecewise((nan, x <= 0), (0, (x >= 0) & (y > x) & (y - x <= 0)),"
        " (x - y/2, (y > x) & (y - x <= 0)), (y/2 - x, (x >= 0) & (y > x)),"
        " (0, y > x), (nan, True)).simplify()"
    ),
    "Piecewise((2, And(Eq(x, 2), Ge(y, 0))), (x, True)).simplify()",
    "Piecewise((1, Eq(x, 0)), (sin(x)/x, True)).simplify()",
    "Piecewise((1, Eq(x, 0)), (sin(x) + 1 + x, True)).simplify()",
    "Piecewise((0, Eq(x, 0)), (sin(x), True)).simplify()",
    "Piecewise((x + 1, x < -1), (x**2, x < 1), (2*x, True)).simplify()",
    "Piecewise((x, x<0), (0, y>1)).as_expr_set_pairs()",
    "piecewise_exclusive(Piecewise((0, x < 0), (S.Half, x <= 0), (1, True)) + 2)",
    (
        "piecewise_exclusive(Piecewise((Piecewise((1, xr < 0), (2, True), evaluate=False),"
        " yr < 0), (3, True), evaluate=False))"
    ),
    (
        "piecewise_exclusive(Piecewise((Piecewise((1, xr < 0), (2, True), evaluate=False),"
        " yr < 0), (3, True), evaluate=False), deep=False)"
    ),
    (),
    "Piecewise((1, x > 1), (2, y > 1))._intervals(x)",
    "Piecewise((1, x > 1), (2, Eq(x, 3)), (3, True))._intervals(x, err_on_Eq=True)",
    "Piecewise((1, (x > 1) & Ne(x, 2)), (3, True))._intervals(x)",
    "Piecewise((1, (x > 1) & (x < 5) & Ne(x, 2) & Ne(x, 3)), (3, True))._intervals(x)",
    "Piecewise((1, (x > 1) | (x < -1)), (3, True))._intervals(x)",
    "Piecewise((1, x**2 > 4), (3, True))._intervals(x)",
]

CASES += [
    "isolve(((x - 1)*(x - 2) + I)*((x - 1)*(x - 2) + 2*I) < 0, x)",
    "isolve((x**2 - 3*x*I + 2)/x < 0, x)",
    "isolve(Abs(x - 1) > Abs(x + 1), x)",
    # piecewise_fold of an ITE condition, the rewrite as ITE (as_set)
    "piecewise_fold(Piecewise((x, ITE(a, b, c)), (y, True)))",
    "piecewise_fold(Piecewise((Piecewise((x, a), (z, True)), ITE(a, b, c)), (y, True)))",
    "Piecewise((1, x > 0), (2, True)).rewrite(ITE)",
    "Piecewise((1, x**2 > 1), (2, x**2 <= 1)).rewrite(ITE)",
    "Piecewise((1, x > 0), (2, x <= 0)).rewrite(ITE)",
    "Piecewise((1, x > y), (2, True)).rewrite(ITE)",
    "Piecewise((1, x > y), (2, x <= y)).rewrite(ITE)",
    "Piecewise((a, x > 0), (b, (x <= 0) & (x > -1)), (c, x <= -1)).rewrite(ITE)",
    "Piecewise((a, Abs(x) > 1), (b, Abs(x) <= 1)).rewrite(ITE)",
    "Piecewise((a, x > 1), (b, x < 0)).rewrite(ITE)",
    # an Or whose relationals are complementary once rebuilt
    (
        "Piecewise((-x, Or(x >= 0, x <= 3)), (-x, Or(x < 0, Not(x >= 0))),"
        " (2, Or(x <= 0, x > 3, x < -1)), (5, True))._intervals(x)"
    ),
    # periodic functions (function_range) and logarithms
    "reduce_inequalities(Ge(sin(x) + x, 1))",
    # (a periodic condition keeps every period here, unlike SymPy:
    # test_periodic_inequalities.py)
    "simplify(And(x < 1, sin(x) < 3))",
    "_solve_inequality(log(x, 3) <= 2, x)",
]

# Consequences of the adopted #30885 endpoint correction, not new input
# substitutions or a general canonical-form retarget. Keep both real 1.14 and
# independently checked pinned-master forms explicit.
ADOPTED_ENDPOINTS = {
    "simplify(And(1/x > 1, x < 3))": (
        "ERR TypeError: Invalid comparison of non-real zoo",
        "And(StrictGreaterThan(Symbol('x'), Integer(0)), StrictLessThan(Symbol('x'), Integer(1)))",
    ),
    "simplify(Not(And(x > 1, x < 3)))": (
        "Or(GreaterThan(Symbol('x'), Integer(3)), StrictLessThan(Symbol('x'), Integer(1)))",
        "Or(GreaterThan(Symbol('x'), Integer(3)), LessThan(Symbol('x'), Integer(1)))",
    ),
    "piecewise_exclusive(Piecewise((1, (x > 0) & (x < 2)), (2, x > 1), (3, True)))": (
        (
            "Piecewise(ExprCondPair(Integer(1), And(StrictGreaterThan(Symbol('x'), Integer(0)), StrictLessThan(Symbol('x'), Integer(2)))), "
            "ExprCondPair(Integer(2), And(StrictGreaterThan(Symbol('x'), Integer(1)), Or(GreaterThan(Symbol('x'), Integer(2)), StrictLessThan(Symbol('x'), Integer(0))))), "
            "ExprCondPair(Integer(3), And(StrictLessThan(Symbol('x'), Integer(1)), Or(LessThan(Symbol('x'), Integer(0)), StrictGreaterThan(Symbol('x'), Integer(2))))))"
        ),
        (
            "Piecewise(ExprCondPair(Integer(1), And(StrictGreaterThan(Symbol('x'), Integer(0)), StrictLessThan(Symbol('x'), Integer(2)))), "
            "ExprCondPair(Integer(2), And(StrictGreaterThan(Symbol('x'), Integer(1)), Or(GreaterThan(Symbol('x'), Integer(2)), LessThan(Symbol('x'), Integer(0))))), "
            "ExprCondPair(Integer(3), And(StrictLessThan(Symbol('x'), Integer(1)), Or(LessThan(Symbol('x'), Integer(0)), StrictGreaterThan(Symbol('x'), Integer(2))))))"
        ),
    ),
}


def namespace(M, ineq):
    ns = public(M)
    ns.update(public(ineq, "__"))
    ns.update(
        psolve=ineq.solve_poly_inequality, isolve=ineq.solve_univariate_inequality
    )
    ns.update({k: M.Symbol(k) for k in "xyzabc"})
    ns.update(
        xr=M.Symbol("x", real=True),
        yr=M.Symbol("yr", real=True),
        L=M.Symbol("L", nonnegative=True),
        xe=M.Symbol("x", extended_real=True),
        nr=M.Symbol("nr", extended_real=False),
        nz=M.Symbol("nz", nonzero=True),
        p=M.Symbol("p", positive=True),
        n=M.Symbol("n"),
        nn=M.Symbol("n", negative=True),
        c1=M.Symbol("c1", positive=True),
    )
    return ns


def run(M, ineq, c):
    try:
        r = eval(c, namespace(M, ineq))
        if isinstance(r, (bool, list, tuple)):
            return M.srepr(r) if not isinstance(r, bool) else repr(r)
        return M.srepr(r)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    actual = run(sympy_bela, bela_ineq, src)
    reference = run(sympy, sympy_ineq, src)
    if src == "simplify(Piecewise((1, Ne(x, 1)), (0, True)))":
        # Ordering a complex number is undefined; x != 1 is not.
        M = sympy_bela
        ns = namespace(M, bela_ineq)
        pw = eval(src, ns)
        assert pw.subs(ns["x"], M.I) == 1
        assert pw.subs(ns["x"], 1) == 0
        return
    if src in ADOPTED_ENDPOINTS:
        old, expected = ADOPTED_ENDPOINTS[src]
        assert reference == old
        assert actual == expected
    else:
        assert actual == display_expected(__name__, reference)


def test_pt_unsigned_infinity_midpoint():
    # bela returns 1 here (unlike SymPy); a binding migration must not
    # silently change that existing behaviour of the inequalities helper.
    assert bela_ineq._pt(sympy_bela.zoo, sympy_bela.Integer(2)) == 1
