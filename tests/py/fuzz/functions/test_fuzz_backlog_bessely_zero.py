"""The zero-argument Bessel Y branch must short-circuit before floor(NaN)."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
import sympy as S
import sympy_bela.sympy as R


def observe(lib, expression, digits):
    try:
        return "ok", lib.srepr(lib.sympify(expression).evalf(digits))
    except Exception as error:  # noqa: BLE001 - compare exact numerical API errors
        return "err", type(error).__name__, str(error)


@pytest.mark.parametrize("digits", [2, 15, 50])
@pytest.mark.parametrize("zero", ["0", "Float('-0.0')"])
@pytest.mark.parametrize(
    "order",
    [
        "nan",
        "oo",
        "-oo",
        "0",
        "1",
        "-1",
        "Rational(5,4)",
        "Rational(-5,4)",
        "Rational(-9,4)",
        "Rational(-1,2)",
        "I",
        "1+I",
    ],
)
def test_zero_argument_preserves_short_circuit_and_negative_order_errors(
    order, zero, digits
):
    expression = f"bessely({order},{zero},evaluate=False)"
    expected = observe(S, expression, digits)
    if order == "-oo":
        # No value, for which SymPy raises.
        assert expected[0] == "err"
        expected = ("ok", "nan")
    assert observe(R, expression, digits) == expected


@pytest.mark.parametrize("order", ["nan", "oo"])
def test_constructor_keeps_source_behavior_separate_from_held_numeric_path(order):
    for lib in (S, R):
        expression = lib.bessely(lib.sympify(order), lib.Float(0))
        if order == "nan":
            assert expression.func == lib.bessely
            assert expression.evalf(50) is lib.nan
        else:
            # The ordinary +infinite-order constructor is zoo, not held.
            # Its held numerical override is tested separately above.
            assert expression is lib.zoo


def test_exact_original_backlog_expression_and_error_recovery():
    from just.fuzzing._fuzz_ops import outcome

    case = {
        "desc": [
            "mul",
            [
                "fn",
                "sqrt",
                [
                    "fn",
                    "bessely",
                    ["add", ["sym", "x"], ["sym", "z"], ["const", "nan"]],
                    ["mul", ["float", "-0.0", None], ["sym", "x"]],
                ],
            ],
            ["fn", "li", ["fn", "im", ["div", ["sym", "x"], ["float", "0.5", 30]]]],
        ],
        "kind": "expr",
        "op": "evalf",
        "arg": 50,
    }
    assert outcome(case, S) == ["ok", "nan"]
    assert outcome(case, R) == ["ok", "nan"]
    assert R.bessely(R.Rational(-5, 4), 0, evaluate=False).evalf() is R.oo


def test_actual_shrinker_minimum_uses_normal_constructor():
    from just.fuzzing._fuzz_ops import outcome

    case = {
        "desc": ["fn", "bessely", ["const", "nan"], ["int", 0]],
        "kind": "expr",
        "op": "evalf",
        "arg": 50,
    }
    assert outcome(case, S) == ["ok", "nan"]
    assert outcome(case, R) == ["ok", "nan"]
