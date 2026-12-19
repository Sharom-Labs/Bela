"""PR #28148: power heuristics must use the transformed limit point.

For a positive constant b, exp(x*log(b)) tends to zero or positive
infinity according to the sign of x*log(b), not the original point after
x -> -x has already been applied. SymPy 1.14 gets numeric bases wrong.
"""

import pytest
import sympy_bela.sympy as S


@pytest.mark.parametrize(
    ("source", "above_one"),
    [
        ("Integer(2)", True),
        ("Integer(3)", True),
        ("E", True),
        ("Float('0.3')", False),
        ("Rational(1, 2)", False),
        ("Rational(5, 4)", True),
        ("sqrt(2)", True),
        ("1/sqrt(2)", False),
        ("pi", True),
        ("1/pi", False),
    ],
)
@pytest.mark.parametrize("point_sign", [-1, 1])
@pytest.mark.parametrize("scale", [-2, 1, 3])
@pytest.mark.parametrize("unevaluated", [False, True])
@pytest.mark.parametrize("shift", [0, 1])
def test_positive_constant_base_at_infinity(
    source, above_one, point_sign, scale, unevaluated, shift
):
    x = S.Symbol("x")
    base = eval(
        source,
        {
            name: getattr(S, name)
            for name in ("Integer", "Rational", "Float", "sqrt", "pi", "E")
        },
    )
    expression = base ** (scale * x + shift)
    point = point_sign * S.oo
    expected = S.oo if (point_sign * scale > 0) == above_one else S.S.Zero
    # Explicit corrected master oracle, not 1.14's incorrect numeric result.
    result = (
        S.Limit(expression, x, point).doit(deep=False)
        if unevaluated
        else S.limit(expression, x, point)
    )
    assert result == expected
    assert S.srepr(result) == S.srepr(expected)
