"""`And` and `Or` as one relation of SageMath. Skipped without SageMath."""

import itertools

import pytest

pytest.importorskip("sage.all", reason="needs SageMath")

from sympy_bela.sympy import And, Or, Piecewise, symbols

a, b, c = symbols("a b c")


@pytest.mark.parametrize(
    "condition",
    [
        And(a > 0, b > 0),
        Or(a > 0, b < 1),
        And(a >= 1, Or(b <= 0, c >= 1)),
        And(a > 0, Or(b < 0, c > b)),
    ],
    ids=str,
)
def test_same_truth(condition):
    converted = condition._sage_()
    for values in itertools.product((-1, 0, 1, 2), repeat=3):
        point = dict(zip((a, b, c), values, strict=True))
        at = {s._sage_(): v for s, v in point.items()}
        assert bool(converted.subs(at)) == bool(condition.subs(point))


def test_case_distinction():
    converted = Piecewise((a, And(a > 0, b > 0)), (0, True))._sage_()
    assert [converted.subs({a._sage_(): 2, b._sage_(): v}) for v in (1, -1)] == [2, 0]
