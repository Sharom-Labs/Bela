"""simplify (algebraic part) against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "simplify(Piecewise((x, x**5 + x + 3 > 0), (0, True)))",
    "simplify(exp(x)*exp(y))",
    "simplify(Derivative(x**2, x))",
    "simplify(Derivative(x**2, x) + x)",
    "simplify(Subs(f(x)*x, x, 2))",
    "simplify(Derivative(f(x), x)*2 + Derivative(f(x), x))",
    "simplify(Derivative(x*y, x, evaluate=False)/y)",
    "simplify(Derivative(x**2, x) + x, doit=False)",
    "simplify(Subs(f(x)*x, x, 2), doit=False)",
    "simplify(sign(x)*x)",
    "simplify(sign(x))",
    "simplify(sign(x)**2)",
    "simplify(x*sign(x) + 1)",
    "simplify(sign(p))",
    "simplify(Max(x, y)*sign(x))",
    "simplify(Piecewise((x, x > y), (y, True)))",
    "simplify(Piecewise((x**2/x, x > y), (y, True)))",
    "simplify(Piecewise((1, a), (0, True)))",
    "simplify(Piecewise((x, Eq(x, y)), (y, True)))",
    "simplify(Piecewise((x + 1, Eq(x, 1)), (2, True)))",
    "simplify(Piecewise((x, Eq(x, 0)), (0, True)))",
    "simplify(Piecewise((x, Eq(y, 0) & (x > z)), (y, True)))",
    "simplify(x + Piecewise((1, x > y), (2, True)))",
    "simplify(Piecewise((x, x > y), (x, True)))",
    "simplify(Piecewise(((x**2 - 1)/(x - 1), x > y), (2*y, True)))",
    "simplify(Piecewise((0, Eq(x, 0)), (x/Abs(x), True)))",
    "simplify(Abs(x)*sign(x))",
    "simplify(sign(x)*sign(y))",
    "simplify(Piecewise((1, a & b), (2, a | b), (3, True)))",
    "Abs(x).rewrite(Abs)",
    "sign(x).rewrite(Abs)",
    "Max(x, y).rewrite(Abs)",
    "Min(x, y, z).rewrite(Abs)",
    "(sign(x) + Max(x, 1)).rewrite(Abs)",
    "simplify((x**2 - 1)/(x - 1))",
    "simplify(x/(x**2 + x))",
    "simplify((x + 1)**2 - x**2 - 2*x)",
    "simplify(1/x + 1/y)",
    "simplify((x**3 + x**2 - x - 1)/(x**2 + 2*x + 1))",
    "simplify(x**y*x**z)",
    "simplify(sqrt(x)*sqrt(x))",
    "simplify(sqrt(p**2))",
    "simplify((a*b + a*c)/a)",
    "simplify(2*x + 3*x)",
    "simplify(x)",
    "simplify(0)",
    "simplify(x - x)",
    "simplify(Rational(4, 6))",
    "simplify(log(p) + log(q))",
    "simplify(log(p*q))",
    "simplify(log(x) + log(y))",
    "simplify(log(p**2))",
    "simplify(2*log(p) - log(q))",
    "simplify((x**2 + 2*x + 1)/(x + 1))",
    "simplify(x/(1 + x) + 1/(1 + x))",
    "simplify((a + b)**2 - (a - b)**2)",
    "simplify(x**2*y + x*y**2)",
    "simplify(1/(1/x + 1/y))",
    "simplify((x - 1)*(x + 1) + 1)",
    "simplify(Abs(x)*Abs(y))",
    "simplify(Abs(p))",
    "simplify(Abs(x)**2)",
    "simplify(f(x**2 - x*x))",
    "simplify(f((x**2 - 1)/(x - 1)))",
    "simplify(x**2/x)",
    "simplify(p**a*q**a)",
    "simplify(sqrt(p)*sqrt(q))",
    "simplify(x**(1/2)*x**(3/2))",
    "simplify(-(-x - y))",
    "simplify(-x/(-y - z))",
    "simplify((x + x*y)/x)",
    "simplify(a/b + c/d)",
    "simplify((a/b)/(c/d))",
    "simplify((x**4 - 1)/(x**2 - 1))",
    "simplify(x + y - (x + y))",
    "simplify(2**x*2**y)",
    "simplify(4**x/2**x)",
    "simplify(Max(x, y) + Max(x, y))",
    "simplify(floor(x) + floor(x))",
    "simplify(x*Rational(1, 2) + x/2)",
    "simplify(1.0*x + 2.0*x)",
    "simplify(x/2 + y/3)",
    "simplify((x**2 - y**2)/(x + y))",
    "simplify((2*x + 2)/(x + 1))",
    "simplify(-x - y)",
    "simplify(x - y)",
    "simplify(-(x + 1)/(x - 1))",
    "simplify(1/(x - 1) - 1/(x + 1))",
    "simplify(Eq(x, x))",
    "simplify(Piecewise((x, x > 0), (x, True)))",
    "simplify(x**2 + 2*x*y + y**2)",
    "simplify((x + y)**3)",
    "simplify(log(x**2))",
    "simplify((x**2 + 3*x + 2)/(x**2 + 4*x + 3))",
    "simplify(x*y/(x*y + x))",
    "simplify(1/(x*y) + 1/(x*z))",
    "cancel(2*3**Rational(1,3)*5**Rational(2,3)*x**2/3 - 3**Rational(1,3)*5**Rational(2,3)*x)",
    "cancel(sqrt(2)*sqrt(3)*x + sqrt(6))",
    "cancel(sqrt(2)*x + 2**Rational(1,3)*sqrt(2))",
    "simplify(2*3**Rational(1,3)*5**Rational(2,3)*x*(x - Rational(3,2))/3)",
    "factor_terms(sqrt(2)*x + sqrt(6), radical=True)",
    "factor_terms(x/2 + y/3, clear=True)",
    "factor_terms(1/x + 1/y, fraction=True)",
    "factor_terms(-x - y, sign=False)",
    "factor_terms(-2*x - 4*y)",
    "simplify(Piecewise((x, x > 1), (0, True)))",
    "simplify(Piecewise((1, x < 0), (2, x < 1), (3, True)))",
    "simplify(Piecewise((1, x < 2), (2, (x > 1) & (x < 3)), (3, True)))",
    "simplify(Piecewise((1, x >= 2), (2, x <= 1)))",
    # a string is sympified with rational=
    "simplify('0.9 - 0.8 - 0.1')",
    "simplify('0.5*x + 0.25', rational=True)",
    "simplify('0.5*x + 0.25', rational=None)",
    # Relational._eval_simplify scales by gcd(m), 1.0 with a Float
    "simplify(Gt(Float('0.1')*z, y + x))",
    "simplify(Ne(Float('2.0e+10')*x, y + z))",
    "simplify(Lt(x + y, z/Float('1.0', 30)))",
    # done(): beta.doit, and exp_polar is an ExpBase
    "simplify(beta(x, 1))",
    "simplify(beta(1, x))",
    "simplify(beta(x, x + 1))",
    "simplify(exp_polar(Piecewise((0, x > 0), (1, True))))",
    # posify sympifies first: a matrix stays a matrix
    "str(posify(Matrix([[1, 2, 3], [4, 5, 6*Abs(x)]])))",
    "type(posify(Matrix([[1, 2, 3], [4, 5, 6*Abs(x)]]))[0]).__name__",
    "str(posify([x**2 - 4, x]))",
    "str(posify((x, p, x + p)))",
    "str(posify(x + p))",
]


def namespace(M):
    ns = public(M)
    ns.update({k: M.Symbol(k) for k in "xyzabcd"})
    ns.update(
        p=M.Symbol("p", positive=True),
        q=M.Symbol("q", positive=True),
        f=M.Function("f"),
    )
    return ns


def run(M, c):
    try:
        return M.srepr(eval(c, namespace(M)))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    ours, theirs = run(sympy_bela, src), run(sympy, src)
    if src == "simplify(x**2 + 2*x*y + y**2)":
        # The factored form is shorter; SymPy leaves the sum.
        x, y = sympy_bela.symbols("x y")
        assert ours == sympy_bela.srepr((x + y) ** 2)
        assert theirs == sympy_bela.srepr(sympy_bela.expand((x + y) ** 2))
    else:
        assert ours == theirs


def test_simplify_keeps_a_periodic_condition():
    # SymPy cuts it to the first period, 0 < x < pi.
    x = sympy_bela.Symbol("x")
    piecewise = sympy_bela.Piecewise((x, sympy_bela.sin(x) > 0), (0, True))
    assert sympy_bela.simplify(piecewise).subs(x, 7) == 7
