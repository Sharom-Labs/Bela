"""Derivative-local free-symbol reuse must respect binding and user hooks."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("m", [sympy, sympy_bela], ids=["sympy", "sympy_bela"])
@pytest.mark.parametrize("nested", [False, True], ids=["opaque", "opaque-child"])
def test_mutable_free_symbols_hooks_are_not_cached(m, nested):
    x, y = m.symbols("x y")
    state = {"active": True}

    class Changing(m.Expr):
        is_commutative = True

        @property
        def free_symbols(self):
            return {x} if state["active"] else {y}

        def _eval_derivative(self, variable):
            return m.Integer(7)

    changing = Changing(x)
    target = m.sin(changing) if nested else changing

    class Driver(m.Expr):
        is_commutative = True

        def _eval_derivative(self, variable):
            state["active"] = True
            first = target.diff(variable)
            state["active"] = False
            second = target.diff(variable)
            assert second == 0
            return first

    expected = 7 * m.cos(changing) if nested else m.Integer(7)
    assert Driver(x).diff(x) == expected
    assert target.diff(x) == 0


@pytest.mark.parametrize(
    "source",
    [
        "sin(x*y)*exp(x + y)",
        "Derivative(f(x, y), (x, n), evaluate=False)",
        "Subs(f(x, y), x, y**2)",
        "Lambda(x, sin(x*y))",
        "Integral(sin(x*y), (x, 0, y))",
        "Sum(x*y, (x, 1, n))",
        "Piecewise((x*y, x > 0), (y**2, True))",
    ],
)
def test_bound_variables_and_repeated_derivatives_match_sympy(source):
    results = []
    for m in [sympy, sympy_bela]:
        x, y, n = m.symbols("x y n")
        ns = {
            name: getattr(m, name)
            for name in (
                "sin",
                "exp",
                "Derivative",
                "Subs",
                "Lambda",
                "Integral",
                "Sum",
                "Piecewise",
            )
        }
        ns.update(x=x, y=y, n=n, f=m.Function("f"))
        expression = eval(source, ns)
        results.append(
            [
                m.srepr(expression.diff(x)),
                m.srepr(expression.diff(y)),
                m.srepr(expression.diff(x, y)),
                m.srepr(expression.diff(y, x)),
            ]
        )
    assert results[0] == results[1]
