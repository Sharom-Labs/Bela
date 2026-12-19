"""Piecewise solving simplifies substituted conditions with constant measure."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "solve(x+Piecewise((0,x-2>x),(1/r,True)),x)",
        "solve(x+Piecewise((0,x-2>x),(1/r,True)),x,simplify=False)",
        "solve(2/y+x+Piecewise((2,0<=x),(x,True)),x)",
        "solve(x+Piecewise((0,1-x>=x),(S.Half/q,True)),x)",
        "solve(Piecewise((1,x<=Piecewise((2,Ne(1,p)),(y,True))),(50*x**pi,True)),x)",
        "solve(sin(Piecewise((x,x>0),(1,True))/((m+x)*p)),x)",
        # simplify_logic simplifies each relational with the default measure
        "solve(n*sqrt(-1-x) + Piecewise((tan(Piecewise((y, Ne(x, r)), (2, True))), x > z), (0, True)), x)",
        "solve(n*sqrt(-1-x) + Piecewise((tan(Piecewise((y, Ne(x, r)), (2, True))), x**2 > z), (0, True)), x)",
        "solve(n*sqrt(-1-x) + Piecewise((y, (x > z) & (x < 2*r)), (0, True)), x)",
        (
            "solve(-(r*Abs(y)*m/12 + Piecewise((pi**x, x - k > w), (n/r, True))"
            " + Piecewise((Piecewise((1, z >= 100), (pi, True)), S(1)/3 <= -r), (3*y/4, True))))"
        ),
    ],
)
def test_piecewise_condition_measure(source, sympy_reference):
    def outcome(module):
        ns = public(module)
        ns.update(zip("xyz", module.symbols("x y z")))
        ns.update(
            p=module.Symbol("p", positive=True),
            q=module.Symbol("q", rational=True),
            r=module.Symbol("r", real=True),
            m=module.Symbol("m", integer=True, nonnegative=True),
            n=module.Symbol("n", negative=True),
            k=module.Symbol("k", integer=True),
            w=module.Symbol("w", nonzero=True),
        )
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = sympy_reference.expected_value(
        (
            "test_piecewise_condition_measure",
            source,
        ),
        lambda: outcome(sympy),
    )
    assert outcome(sympy_bela) == expected


def test_solving_restores_the_default_simplify_measure(sympy_reference):
    def outcome(module):
        x = module.Symbol("x")
        r = module.Symbol("r", real=True)
        expr = x + module.Piecewise((0, x - 2 > x), (1 / r, True))
        relation = module.And(module.Ne(x, 0), module.Le(x, 0))
        result = []
        for _ in range(2):
            result.extend(
                [
                    module.srepr(module.simplify(relation)),
                    module.srepr(module.solve(expr, x)),
                ]
            )
        return result

    expected = sympy_reference.expected_value(
        ("test_solving_restores_the_default_simplify_measure",), lambda: outcome(sympy)
    )
    assert outcome(sympy_bela) == expected
