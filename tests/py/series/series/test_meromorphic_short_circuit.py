"""Add/Mul meromorphicity consumes _fuzzy_group's generator lazily."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from verified_sympy_bugs import corrected


def namespace(module):
    ns = public(module)
    ns.update(zip(["x", "y", "z"], module.symbols("x y z")))
    ns.update(
        k=module.Symbol("k", integer=True),
        r=module.Symbol("r", real=True),
        p=module.Symbol("p", positive=True),
        n=module.Symbol("n", integer=True),
        B=module.Symbol("B", commutative=False),
    )
    return ns


@pytest.mark.parametrize("constructor", ["Add", "Mul"])
@pytest.mark.parametrize(
    "terms",
    [
        "ff(2,y), bad",
        "f(x), bad",
        "log(x), sin(1/x), bad",
    ],
)
def test_meromorphic_group_skips_unvisited_errors(constructor, terms):
    def run(module):
        ns = namespace(module)
        ns["f"] = module.Function("f")
        ns["bad"] = eval("Piecewise((0,Eq((r+x)**2,-1)),(Rational(1,3),True))", ns)
        e = eval(f"{constructor}({terms},evaluate=False)", ns)
        return e.is_meromorphic(ns["x"], 0)

    assert run(sympy_bela) == run(sympy) is None


@pytest.mark.parametrize("direction", ["+", "-", "+-"])
@pytest.mark.parametrize(
    "expression",
    [
        "(Piecewise((0,Eq((r+x)**2,-1)),(Rational(1,3),True))*z*(2*x+ff(2,y)))",
        "Piecewise((0,Ne(x*x,p)),(n,True))-atanh(x+Rational(2,3))**Rational(1,3)",
        "cot(z)/Piecewise((B,Ge(x**x,0)),(1,True))",
        "factorial(x)+Piecewise((0,Gt(0,x/y)),(1,True))",
    ],
)
def test_limits_after_lazy_meromorphic_group(expression, direction):
    def run(module):
        ns = namespace(module)
        return module.srepr(
            module.limit(eval(expression, ns), ns["x"], 0, dir=direction)
        )

    if "x**x" in expression and direction != "+":
        # x**x isn't real on the left of zero: the condition can't be decided.
        if direction == "-":
            assert run(sympy_bela).startswith("Limit(")
        else:
            with pytest.raises(ValueError, match="limit does not exist"):
                run(sympy_bela)
        return
    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "operation",
    [
        "series(cos(Piecewise((0,Ne(0,r**x)),(1,True))-harmonic(E)),x,0,6)",
        "sin(sqrt(y)+Piecewise((0,Lt(0,x/r)),(2,True))).nseries(x,0,3)",
        (
            "series(exp(Abs(li(-1))+Piecewise((x,Piecewise((1,Eq(x,1)),(k,True))),"
            "(x/Rational(-5,6),True))),x,oo,2)"
        ),
    ],
)
def test_series_after_lazy_meromorphic_group(operation):
    def run(module):
        return module.srepr(eval(operation, namespace(module)))

    if operation == "series(cos(Piecewise((0,Ne(0,r**x)),(1,True))-harmonic(E)),x,0,6)":
        # At the allowed r=0 and every positive x, 0**x=0: the value is
        # cos(1-harmonic(E)), not the reference's cos(harmonic(E)). Native
        # deliberately refuses this undecided germ rather than erasing it.
        expected = corrected(
            ("series.piecewise-punctured", "zero-base-power"), ("ok", run(sympy))
        )
        try:
            actual = ("ok", run(sympy_bela))
        except NotImplementedError:
            actual = ("err", "NotImplementedError")
        assert actual == expected
    else:
        assert run(sympy_bela) == run(sympy)
