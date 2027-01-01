"""gammasimp, combsimp, simplify of gamma functions and factorials, and
rewrites between gamma, factorial, binomial, rf and ff, against SymPy.

Cases from sympy/simplify/tests/test_gammasimp.py, test_combsimp.py and the
factorial rewrite tests.
"""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

# gammasimp and combsimp
GAMMASIMP = [
    "gammasimp(factorial(n + 2))",
    "gammasimp(binomial(n, k))",
    "gammasimp(gamma(x)*gamma(x + S.Half)*gamma(y)/gamma(x + y))",
    "gammasimp(gamma(S.Half + x/2)*gamma(1 + x/2)/gamma(1 + x)/sqrt(pi)*2**x)",
    "gammasimp(gamma(2*x)/gamma(x))",
    "gammasimp((-gamma(k)*gamma(k + 2) + gamma(k + 1)**2)/gamma(k)**2)",
    "gammasimp(1/((-gamma(k)*gamma(k + 2) + gamma(k + 1)**2)/gamma(k)**2))",
    "gammasimp((gamma(x) + gamma(x + 1))/gamma(x))",
    "gammasimp(1/((gamma(x) + gamma(x + 1))/gamma(x)))",
    "gammasimp((gamma(x) + gamma(x + 2))*(gamma(x - 1) + gamma(x))/gamma(x))",
    "gammasimp(((-gamma(k)*gamma(k + 2) + gamma(k + 1)**2)/gamma(k)**2)**2)",
    "gammasimp(((-gamma(k)*gamma(k + 2) + gamma(k + 1)**2)/gamma(k)**2)**2/gamma(k + 1))",
    "gammasimp(gamma(2*k)/gamma(k)*gamma(k + Rational(5,6))*gamma(k + Rational(7,6)))",
    "gammasimp(rf(x + n, k)*binomial(n, k))",
    "gammasimp(gamma(2*k)/gamma(k)*gamma(-k - Rational(1, 2)))",
    "gammasimp(gamma(k)*gamma(k + Rational(1, 3))*gamma(k + Rational(2, 3))/gamma(k*Rational(3, 2)))",
    "gammasimp(binomial(n + 2, k + S.Half))",
    "gammasimp(binomial(n + 2, k + 2.0))",
    "gammasimp(gamma(n + Rational(1, 3))*gamma(n + Rational(2, 3)))",
    "gammasimp(gamma(4*n + S.Half)/gamma(2*n - Rational(3, 4)))",
    "gammasimp(gamma(exp(i)))",
    "gammasimp(gamma(m + 3))",
    "gammasimp(gamma(m + 1)/(gamma(i + 1)*gamma(-i + m + 1)))",
    "gammasimp(x + gamma(y))",
    "gammasimp(Function('f')(x) + gamma(y))",
    "gammasimp(cos(x) + gamma(y))",
    "1/gammasimp(1/(x + gamma(y)))",
    "gammasimp(Function('f')(x + gamma(y)))",
    "gamma(x).gammasimp()",
    "factorial(n).combsimp()",
    "gammasimp(gamma(x)/gamma(x - 3))",
    "combsimp(rf(x, y))",
    "combsimp(rf(n, k))",
    "gammasimp(rf(x, y))",
    "gammasimp(rf(x,y)/rf(x,y+1))",
    "gammasimp(factorial2(n))",
    "gammasimp(sin(x))",
    "gammasimp(1)",
    "gammasimp(x)",
    "gammasimp(catalan(x))",
    "gammasimp(beta(x, y))",
    "gammasimp(beta(x, y)*(x+y)/x)",
    "gammasimp(Eq(gamma(x+1), x*gamma(x)))",
    "gammasimp(gamma(x)*gamma(x + Rational(1,3))*gamma(x + Rational(5,3)))",
    "gammasimp(gamma(x)*gamma(x+S.Half))",
    "gammasimp(gamma(x)*gamma(x+Rational(1,3))*gamma(x+Rational(2,3)))",
    "gammasimp(gamma(x + S.Half)*gamma(x + 0.5))",
    "gammasimp(gamma(x + 0.5)/gamma(2*x))",
    "gammasimp(gamma(x + 2.0)*gamma(x)**2)",
    "combsimp(gamma(-m + 2.0)*factorial(-m - 1)**2/(rf(3*k + 2, x/2 - 1) + 1))",
]

# rewrite(gamma), rewrite(factorial) and the others
REWRITE = [
    "factorial(x).rewrite(gamma)",
    "factorial(n+1).rewrite(gamma)",
    "factorial2(x).rewrite(gamma)",
    "rf(x, y).rewrite(gamma)",
    "rf(x, y).rewrite(gamma, piecewise=False)",
    "rf(-q, y).rewrite(gamma, piecewise=False)",
    "rf(q, y).rewrite(gamma)",
    "rf(-q, y).rewrite(gamma)",
    "ff(x, y).rewrite(gamma)",
    "ff(x, y).rewrite(gamma, piecewise=False)",
    "ff(-q, y).rewrite(gamma, piecewise=False)",
    "ff(-q, y).rewrite(gamma)",
    "binomial(x, y).rewrite(gamma)",
    "catalan(x).rewrite(gamma)",
    "gamma(x).rewrite(factorial)",
    "gamma(x+1).rewrite(factorial)",
    "rf(x, k).rewrite(factorial)",
    "binomial(x, y).rewrite(factorial)",
    "catalan(n).rewrite(binomial)",
    "binomial(x, k).rewrite(ff)",
    "binomial(x, y).rewrite(ff)",
    "(factorial(x) + binomial(x, y)*gamma(x)).rewrite(gamma)",
    "(gamma(x)*factorial(x+1)).rewrite(factorial)",
    "sin(factorial(x)).rewrite(gamma)",
    "rf(p, k).rewrite(gamma)",
    "ff(p, k).rewrite(gamma)",
    "rf(-p, k).rewrite(gamma)",
    "ff(-p, k).rewrite(gamma)",
    'rf(x, k).rewrite("gamma")',
]

# simplify's combsimp step and CombinatorialFunction._eval_simplify
SIMPLIFY = [
    "simplify(gamma(x)*gamma(1-x))",
    "simplify(gammasimp(rf(x + n, k)*binomial(n, k)))",
    "simplify(gamma(x+1)/gamma(x))",
    "simplify(factorial(n)/factorial(n-1))",
    "simplify(factorial(n))",
    "simplify(factorial(x))",
    "simplify(binomial(n, n-k))",
    "simplify(binomial(n+1, k+1)/binomial(n, k))",
    "simplify(rf(x, n)/rf(x, n-1))",
    "simplify(gamma(x)*x + gamma(x+1))",
    "simplify(factorial(n+1)/factorial(n) + 1)",
    "simplify(binomial(x, 2))",
    "simplify(rf(x, y))",
    "simplify(ff(x, y))",
    "simplify(factorial2(n))",
    "simplify(catalan(n))",
    "simplify(catalan(n)/catalan(n-1))",
    "simplify(beta(x, y))",
    "simplify(factorial(n)**2/factorial(n-3))",
    "simplify(x*gamma(x)/gamma(x+1) + y)",
    "simplify(log(factorial(n)/factorial(n-1)))",
    "simplify(factorial(n)/(factorial(k)*factorial(n - k)))",
    "simplify(binomial(n, k)*factorial(k))",
    "simplify(factorial(n), ratio=oo)",
    "simplify(binomial(n+2, k)/binomial(n, k))",
]

# _peeloff_pi with a rational symbolic multiple of pi (the reflection step's sin)
TRIG = [
    "sin(pi*n*k + pi/3)",
    "cos(2*pi*k+pi/3)",
    "sin(pi*k + 2*pi/3)",
    "cos(pi*k + pi/6)",
    "tan(pi*k + pi/6)",
    "cot(pi*k + pi/6)",
    "tan(pi*k/2 + pi/6)",
    "sin(pi*k/3+x)",
    "cos(pi*k*Rational(3,2) + pi/3 + x)",
    "sin(pi*x+pi/3)",
    "sec(pi*k+pi/3)",
    "sin(q*pi + pi/3)",
    "cos(pi*n + x)",
]

# SymPy raises AttributeError on the Float in the multiplication theorem's run.
EXCEPTIONS = [
    "gammasimp(gamma(x + S.Half)*gamma(x + 0.25))",
]

CASES = GAMMASIMP + REWRITE + SIMPLIFY + TRIG


def namespace(M):
    ns = public(M, "__")
    ns.update({k: M.Symbol(k) for k in "xyzabc"})
    for k in "nkmij":
        ns[k] = M.Symbol(k, integer=True)
    ns["p"] = M.Symbol("p", integer=True, positive=True)
    ns["q"] = M.Symbol("q", positive=True)
    return ns


def run(M, c):
    try:
        return M.srepr(eval(c, namespace(M)))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("src", EXCEPTIONS)
def test_same_exception_as_sympy(src):
    expected = run(sympy, src)
    if src == "gammasimp(gamma(x + S.Half)*gamma(x + 0.25))":
        # Only SymPy takes the Float for a fraction; there is nothing to combine.
        assert expected.startswith("ERR AttributeError")
        expected = run(sympy, "gamma(x + S.Half)*gamma(x + 0.25)")
    assert run(sympy_bela, src) == expected


@pytest.mark.parametrize("multiple, with_binomial", [(1, False), (2, False), (1, True)])
def test_combsimp_keeps_integer_specializations_of_coupled_rising_factorial(
    multiple, with_binomial
):
    n = sympy_bela.Symbol("n", integer=True)
    expression = sympy_bela.rf(multiple * n, n)
    if with_binomial:
        expression *= sympy_bela.binomial(2 * n, n)
    result = sympy_bela.combsimp(expression)
    start = -5 if multiple == 1 and not with_binomial else 0
    for value in range(start, 6):
        assert result.subs(n, value) == expression.subs(n, value)
