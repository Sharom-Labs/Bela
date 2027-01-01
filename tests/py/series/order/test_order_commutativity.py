"""Order has unknown commutativity, including inside Piecewise terms."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from relational_display import assert_relational_display


@pytest.mark.parametrize(
    "case", ["order", "piecewise", "sum", "series", "add_order", "mul_order"]
)
def test_order_commutativity_and_print_order(case):
    def outcome(module):
        x = module.Symbol("x")
        order = module.Order(x**-4, (x, module.oo))
        piecewise = module.Piecewise((order, x > 1), (module.zoo, True))
        if case == "order":
            value = order
        elif case == "piecewise":
            value = piecewise
        elif case == "sum":
            value = 1 + piecewise
        elif case == "add_order":
            value = 1 + order
        elif case == "mul_order":
            value = x * (1 + order)
        else:
            value = module.series(
                module.Piecewise((x, x > 1), (0, True)) ** -5 + 1,
                x,
                module.oo,
                4,
            )
        return module.srepr(value), value.is_commutative, str(value)

    actual, reference = outcome(sympy_bela), outcome(sympy)
    assert actual[:2] == reference[:2]
    assert_relational_display(actual[2], reference[2])


def test_a_power_with_a_parameter_stays_in_the_series():
    # SymPy gives `1 + O(x**-4)` for `x > 1`. That drops `x**(-1/p)`, which is
    # larger than `x**-4` for every `p` above 1/4.
    x = sympy_bela.Symbol("x")
    p = sympy_bela.Symbol("p", positive=True)
    f = sympy_bela.Piecewise((x, x > 1), (0, True))
    value = sympy_bela.series(sympy_bela.root(f, -p) + 1, x, sympy_bela.oo, 4)
    assert value.is_commutative
    there = value.removeO().subs({x: 9, p: 2})
    assert there == sympy_bela.Rational(4, 3)


@pytest.mark.parametrize("op", ["transpose", "adjoint", "conjugate"])
@pytest.mark.parametrize(
    "src", ["Order(x)", "Order(x**2, (x, oo))", "Order(I*x)", "Order(x*y, x, y)"]
)
def test_order_conjugation_hooks(op, src):
    """Order._eval_transpose/_eval_conjugate apply to the expression even
    though an Order's own commutativity is unknown."""

    def outcome(module):
        ns = vars(module).copy()
        ns["x"] = module.Symbol("x")
        ns["y"] = module.Symbol("y")
        try:
            return module.srepr(getattr(module, op)(eval(src, ns)))
        except Exception as error:  # noqa: BLE001
            return type(error).__name__, str(error)

    assert outcome(sympy_bela) == outcome(sympy)
