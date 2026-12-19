"""Functions added for the SymPy functions module against SymPy:
``real_root``, ``Rem``, ``subfactorial``, the Mathieu functions,
``SingularityFunction``, ``DiracDelta.is_simple`` and the ``diracdelta``
expand hint, and ``Min``/``Max`` connectivity."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from relational_display import assert_structural_and_relational_display

CASES = [
    # real_root
    "real_root(x, y)",
    "real_root(-8, 3, evaluate=False)",
    "real_root(x**Rational(1, 3) + (-p)**Rational(1, 5))",
    "real_root(n**Rational(1, 3))",
    # Rem
    "Rem(Rational(7, 2), 2)",
    "Rem(5.5, 2)",
    "Rem(x**3, y)",
    "Rem(x**3, y).subs({x: -5, y: 3})",
    "Rem(x, x)",
    "Rem(i, 1)",
    "Rem(x, 0)",
    "Rem(oo, 2)",
    "Rem(nan, 2)",
    # subfactorial
    "subfactorial(-1)",
    "subfactorial(x).rewrite(gamma)",
    "subfactorial(p).is_integer",
    "subfactorial(i).is_integer",
    "subfactorial(j).is_even",
    "subfactorial(x).diff(x)",
    # Mathieu
    "mathieus(a, q, -z)",
    "mathieuc(a, q, -z)",
    "mathieusprime(a, q, -z)",
    "mathieucprime(a, q, -z)",
    "mathieuc(a, q, z).diff(q)",
    # SingularityFunction
    "SingularityFunction(x, a, I)",
    "SingularityFunction(x, a, -5)",
    "SingularityFunction(x, 4, 0).diff(x, 2)",
    "SingularityFunction(x, a, p).diff(x)",
    "SingularityFunction(x, a, -2).rewrite(Heaviside)",
    "SingularityFunction(x, a, 3).rewrite(DiracDelta)",
    "SingularityFunction(x, a, n).is_real",
    "(x*DiracDelta(x - 10)).rewrite(SingularityFunction)",
    "DiracDelta(y, 1).rewrite(SingularityFunction)",
    "Heaviside(y + 1).rewrite(SingularityFunction)",
    "DiracDelta(x - y).rewrite(SingularityFunction)",
    # DiracDelta and Heaviside
    "DiracDelta(x*y).is_simple(x)",
    "DiracDelta(x**2 - 1).expand(diracdelta=True, wrt=x)",
    "DiracDelta(x**2 + 1).expand(diracdelta=True, wrt=x)",
    "(x*DiracDelta(x*y)).expand(diracdelta=True, wrt=x)",
    "DiracDelta(x*y).expand(diracdelta=True)",
    "DiracDelta(-oo*x, 1)",
    "Heaviside(x).fdiff(2)",
    "Heaviside(x).fdiff(1)",
    # Min/Max
    "Min(cos(x), sin(x)).subs(x, I)",
    "Max(cos(x), sin(x)).subs(x, I)",
    "Min(floor(r), r)",
    "Min(ceiling(r), r)",
    "Max(floor(r), r)",
    "Max(ceiling(r), r)",
    "Max(floor(x), x)",
    "Min(frac(r), r)",
    # LeviCivita, KroneckerDelta, sign, beta, Abs, match_real_imag
    "LeviCivita(x, y, z)",
    "LeviCivita()",
    "[KroneckerDelta(x, y)**k for k in (0, 1, 2, -1, -2, Rational(1, 2))]",
    "KroneckerDelta(x, y)**p",
    "sign(i)**2",
    "sign(Symbol('nz', nonzero=True))**4",
    "sign(Symbol('nz', nonzero=True, integer=True))**3",
    "sign(x)**2",
    "beta(x, y).doit()",
    "beta(Rational(-1, 2), Rational(-3, 2), evaluate=False).doit()",
    "Abs(Interval(2, 3))",
    "Abs(Eq(x, 1))",
    "Abs(S.true)",
    "functions.elementary.exponential.match_real_imag(1 - 2*Symbol('w', imaginary=True))",
    # spherical harmonics (t, f real)
    "Ynm(a, q, t, f).diff(a)",
    "Ynm(2, 1, t, f).rewrite(cos)",
    "Ynm(1, 1, t, f).rewrite(sin)",
    "Ynm(2, 1, t, f).rewrite('polynomial')",
    "Znm(a, q, t, f)",
    # digamma and trigamma
    "digamma(x)",
    "digamma(x, evaluate=False)",
    "digamma(x, evaluate=False).fdiff()",
    "trigamma(x, evaluate=False).fdiff()",
    "digamma(x, evaluate=False).rewrite(polygamma)",
    "digamma(x, evaluate=False).rewrite(harmonic)",
    "trigamma(x, evaluate=False).rewrite(zeta)",
    "trigamma(x, evaluate=False).rewrite(harmonic)",
    "digamma(p, evaluate=False).is_real",
    "trigamma(p, evaluate=False).is_positive",
    "digamma(x, evaluate=False).is_negative",
    "digamma(Rational(1, 2), evaluate=False).evalf()",
    "trigamma(3, evaluate=False).evalf()",
    "digamma(x + 2, evaluate=False).expand(func=True)",
    "digamma(x, evaluate=False).diff(x)",
    "harmonic(x).rewrite(digamma)",
    # Piecewise as KroneckerDelta
    "Piecewise((1, Eq(x, y)), (0, True)).rewrite(KroneckerDelta)",
    "Piecewise((1, Ne(x, y)), (0, True)).rewrite(KroneckerDelta)",
    "Piecewise((x, And(Eq(x, y), Ne(y, z))), (2, Eq(x, z)), (0, True)).rewrite(KroneckerDelta)",
    "Piecewise((1, Or(Eq(x, y), Eq(x, z))), (3, True)).rewrite(KroneckerDelta)",
    "Piecewise((1, Not(Eq(x, y))), (3, True)).rewrite(KroneckerDelta)",
    "Piecewise((1, x > y), (0, True)).rewrite(KroneckerDelta)",
    "Piecewise((1, Eq(x, y))).rewrite(KroneckerDelta)",
    # multigamma
    "str(multigamma(x, y))",
    "multigamma(3, 3)",
    "multigamma(x, 2)",
    "multigamma(x, 2).diff(x)",
    "multigamma(x - 1, 2).expand(func=True)",
    "multigamma(i, 2).rewrite(factorial)",
    "multigamma(1, 3)",
    "multigamma(x, -1)",
    "multigamma(x, Rational(1, 2))",
    "multigamma(S.Half, 3, evaluate=False).is_real",
    "multigamma(0.7, 3, evaluate=False).is_real",
    "multigamma(-1.0, 3, evaluate=False).is_real",
    "multigamma(3, 3, evaluate=False).is_real",
    "conjugate(multigamma(x, 1))",
    # zeta, polygamma and loggamma
    "zeta(x).rewrite(dirichlet_eta, a=2)",
    "zeta(x).rewrite(dirichlet_eta, a=1)",
    "zeta(x).rewrite(dirichlet_eta)",
    "zeta(x, 2).rewrite(dirichlet_eta)",
    "expand_func(zeta(x, j + 1))",
    "expand_func(zeta(x, 3))",
    "expand_func(zeta(-x, -j))",
    "str(polygamma(-2, x).expand(func=True))",
    "type(polygamma(-2, x).expand(func=True) + x**2/2 - x/2 + S(1)/12).__name__",
    "str(polygamma(Rational(1, 2), x).expand(func=True))",
    "str(expand_func(loggamma(Rational(16, 3))))",
    "expand_func(loggamma(Rational(16, 3))).doit()",
    "expand_func(loggamma(Rational(19, 4) - 7)).doit()",
    "str(expand_func(loggamma(Rational(-17, 5))))",
    "loggamma(1/x)._eval_nseries(x, n=3)",
    # meijerg expand_func, exp/log of Sum/Product, arg of exp_polar,
    # principal_branch
    "expand_func(meijerg([[1, 1], []], [[1], [0]], z))",
    "exp(Sum(x*k, (k, 0, y))).expand()",
    "exp(Sum(x*k, (k, 0, y)) + 1).expand()",
    "log(Product(-2, (k, 0, 4))).expand(force=True)",
    "log(Product(-2, (k, 0, 4))).expand()",
    "log(Product(p**k, (k, 1, y))).expand()",
    "arg(exp_polar(4*pi*I))",
    "arg(exp_polar(-7*pi*I))",
    "arg(exp_polar(5 - 3*pi*I/4))",
    "arg(exp_polar(x))",
    "principal_branch(n*exp_polar(pi*I), 2*pi)",
    "principal_branch(exp_polar(-I*pi/2)/polar_lift(n), 2*pi)",
    "principal_branch(exp_polar(3*pi*I)*x, 2*pi)",
    # log of exact complex algebraic numbers
    "[log(exp(m*I*pi/24).rewrite(sqrt)) for m in (-22, -21, -15, -9, -2, 3, 10, 14)]",
    "[log(exp(m*I*pi/10).rewrite(sqrt)) for m in (-9, -8, -3, -1, 2, 4, 7, 9)]",
    "log(-sqrt(6) + sqrt(2) - I*sqrt(6) - I*sqrt(2))",
    "log(-sqrt(6-3*sqrt(2)) - I*sqrt(6+3*sqrt(2)))",
    "log(1 + I*sqrt(2-sqrt(2))/sqrt(2+sqrt(2)))",
    "log((1 + sqrt(2))**2 - 3 - 2*sqrt(2) - I*sqrt(3))",
    "log(sqrt(2-sqrt(5))*(1 + I))",
    # Function-class methods
    "Piecewise((x, x < 0), (x**2, True)).doit()",
    "Piecewise((x, x < 0), (x**2, True)).piecewise_integrate(x)",
    "sign(x).doit()",
    "exp_polar(x).as_base_exp()",
]


def run(M, c):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        z=M.Symbol("z"),
        a=M.Symbol("a"),
        q=M.Symbol("q"),
        n=M.Symbol("n", negative=True),
        k=M.Symbol("k"),
        p=M.Symbol("p", positive=True),
        r=M.Symbol("r", real=True),
        s=M.Symbol("s", real=True),
        t=M.Symbol("theta", real=True),
        f=M.Symbol("phi", real=True),
        i=M.Symbol("i", integer=True),
        j=M.Symbol("j", integer=True, nonnegative=True),
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, (list, tuple)):
        return repr([M.srepr(a) for a in v])
    if isinstance(v, (bool, type(None))):
        return repr(v)
    return M.srepr(v) + " | " + str(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert_structural_and_relational_display(run(sympy_bela, src), run(sympy, src))
