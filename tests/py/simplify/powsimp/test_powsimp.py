"""powsimp, powdenest and expand_log against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "powsimp(x**y*x**z*y**z)",
    "powsimp(x**y*x**z*y**z, combine='exp')",
    "powsimp(x**y*x**z*y**z, combine='base')",
    "powsimp(x**y*x**z*y**z, combine='base', force=True)",
    "powsimp(x*x**y)",
    "powsimp(exp(x)*exp(y)*exp(-x))",
    "powsimp(2**x*3**x)",
    "powsimp(2**x*3**x, combine='base')",
    "powsimp(p**a*q**a)",
    "powsimp(p**a*q**a, combine='base')",
    "powsimp(sqrt(x)*sqrt(y))",
    "powsimp(sqrt(p)*sqrt(q))",
    "powsimp(x**2*x**3)",
    "powsimp(x**Rational(1,2)*x**Rational(1,3))",
    "powsimp(4*2**x)",
    "powsimp(8*2**x)",
    "powsimp(2**x/4)",
    "powsimp(sqrt(2)*sqrt(3))",
    "powsimp(x**y*x)",
    "powsimp((x**y)**z)",
    "powsimp(x**(2*y)*x**y)",
    "powsimp(sqrt(x)*x**Rational(1,3))",
    "powsimp(exp(x)**2*exp(y))",
    "powsimp(a**b*a**c + d)",
    "powsimp(f(x)**2*f(x)**3)",
    "powsimp((x + y)**z*(x + y)**w)",
    "powsimp(x**z*(-x)**z)",
    "powsimp(n**z*(-n)**z)",
    "powsimp(p**z/p**w)",
    "powsimp(p*p**-1)",
    "powsimp(x**2*y**2, combine='base')",
    "powsimp((x*y)**z*x**z, combine='base')",
    "powsimp(2**(x+1)*2**(x-1))",
    "powsimp(sin(x)**2*sin(x))",
    "powsimp(exp(log(x)*y))",
    "powsimp(exp(x)*exp(2*x), deep=True)",
    "powsimp(sqrt(x*y)*sqrt(x), deep=True)",
    "powsimp(x**(y + z)*x**w)",
    "powsimp(3**y*9**y)",
    "powsimp(x**a*y**a, combine='base')",
    "powsimp(a**x*a**y + b**x*b**y)",
    "powsimp(1/sqrt(p)*sqrt(q))",
    "powsimp(Rational(1,2)*2**x)",
    "powsimp(x**y*y**x*x*y)",
    "powdenest((x**(2*a/3))**(3*x))",
    "powdenest(sqrt(x**2))",
    "powdenest((p**a)**b)",
    "powdenest(exp(3*y*log(p)))",
    "powdenest(((x**(2*i))**(3*y))**x, force=False)",
    "powdenest(4**x)",
    "powdenest(8**(2*x))",
    "powdenest((exp(x)**2)**y)",
    "powdenest((p**2)**Rational(1,2))",
    "powdenest(sqrt(p*q)**2)",
    "powdenest((x**y)**2)",
    "expand_log(log(p*q))",
    "expand_log(log(x*y))",
    "expand_log(log(p**2))",
]


def run(M, c):
    ns = public(M)
    ns.update({k: M.Symbol(k) for k in "xyzwabcd"})
    ns.update(
        p=M.Symbol("p", positive=True),
        q=M.Symbol("q", positive=True),
        n=M.Symbol("n", negative=True),
        i=M.Symbol("i", integer=True),
        f=M.Function("f"),
    )
    try:
        return M.srepr(eval(c, ns))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"


CASES += [
    # a Float base is 1 only when exactly 1, not after rounding to a double
    "powsimp(Float('1.0000000000000001', 30)**x)",
    "powsimp(Float('0.99999999999999999', 30)**x)",
    "powsimp(Float('1.0', 30)**x*2)",
    "simplify(cos(Float('1e-20', 60))**x)",
    # a base that is its own negation (zoo*y + zoo) has no -b partner
    "solve(tan(((1 + y)/Integer(0))*x), x)",
    "EulerGamma - x",
    "EulerGamma - GoldenRatio",
    "Catalan - x",
    "TribonacciConstant - 2*x",
]


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("base", ["zoo*x+zoo", "zoo*x+O(x**2)", "x+1"])
@pytest.mark.parametrize("power", [1, 2, -1])
@pytest.mark.parametrize("combine", ["all", "exp", "base"])
@pytest.mark.parametrize("deep", [False, True])
def test_self_negating_base_assignment_order(base, power, combine, deep):
    def outcome(module):
        ns = public(module)
        ns.update(zip("xy", module.symbols("x y")))
        try:
            b = eval(base, ns)
            result = module.powsimp(b**power / ns["y"], combine=combine, deep=deep)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    assert outcome(sympy_bela) == outcome(sympy)
