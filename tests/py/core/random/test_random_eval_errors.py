"""Expr._random: SymPy's values, and NaN where the expression has none."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import load_adoptions
from module_namespace import public

RELATIONAL_ADOPTIONS = load_adoptions("polygamma_relational_adoptions.json")


@pytest.mark.parametrize(
    "source",
    [
        "polygamma(1,-oo)._random()",
        "polygamma(2,-oo)._random()",
        "polygamma(Rational(1,3),-oo)._random()",
        "polygamma(x,-oo)._random(re_min=1,re_max=1,im_min=0,im_max=0)",
        "polygamma(x,-oo)._random(re_min=Rational(1,3),re_max=Rational(1,3),im_min=0,im_max=0)",
        "sqrt(2)._random(3)",
        "sin(x)._random(3,re_min=1,re_max=1,im_min=0,im_max=0)",
        'Function("f")(x)._random()',
        "simplify(Gt(polygamma(x,-oo),1))",
    ],
)
def test_random_eval_errors(source):
    def outcome(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = outcome(sympy)
    if source in RELATIONAL_ADOPTIONS:
        item = RELATIONAL_ADOPTIONS[source]
        assert expected == tuple(item["old_detailed"])
        expected = tuple(item["expected_detailed"])
    if "_random" in source and "-oo" in source:
        # Every value is at a pole's end: there is no number.
        assert outcome(sympy_bela) == ("ok", "nan")
        return
    assert outcome(sympy_bela) == expected


@pytest.mark.parametrize("value", [1, 2, 3])
def test_nonfinite_relational_safety_does_not_evaluate_unknown_order(value):
    item = RELATIONAL_ADOPTIONS["simplify(Gt(polygamma(x,-oo),1))"]
    old_x = sympy.Symbol("x")
    assert (
        sympy.srepr(sympy.Gt(sympy.polygamma(old_x, -sympy.oo), 1)) == item["expected"]
    )
    assert item["expected"] == item["master"]
    x = sympy_bela.Symbol("x")
    original = sympy_bela.Gt(sympy_bela.polygamma(x, -sympy_bela.oo), 1)
    actual = sympy_bela.simplify(original)
    assert actual == original
    assert actual.lhs == original.lhs and actual.rhs == original.rhs
    assert actual.rel_op == original.rel_op == ">"
    # Without a number there, the relation stays undecided at a concrete
    # order too.
    for expression in [original, actual]:
        assert expression.subs(x, value) == sympy_bela.Gt(
            sympy_bela.polygamma(value, -sympy_bela.oo), 1, evaluate=False
        )


@pytest.mark.parametrize("symbolic", [False, True])
def test_random_final_precision_errors_are_not_caught(symbolic):
    def outcome(module):
        class Probe(module.Function):
            nargs = 1

            def _eval_evalf(self, prec):
                if prec > 50:
                    raise ValueError("probe precision too high")
                return module.Float(2, precision=prec)

        expr = Probe(module.Symbol("x") if symbolic else module.Integer(1))
        try:
            return "ok", module.srepr(expr._random(50))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert outcome(sympy_bela) == outcome(sympy)
