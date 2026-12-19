"""Ordering a number against a Python float.

`Integer(1) < 0.5` compares the number with the float's value without
building its `Float`; the answer must be the one comparing with
`Float(0.5)` gives.
"""

import operator

from hypothesis import given
from hypothesis import strategies as st

from sympy_bela.sympy import Float, Integer, Rational, S, pi

ORDERS = (operator.lt, operator.le, operator.gt, operator.ge)

finite = st.floats(allow_nan=False, allow_infinity=False)
numbers = st.one_of(
    st.integers(-(10**30), 10**30).map(Integer),
    st.tuples(st.integers(-(10**20), 10**20), st.integers(1, 10**20)).map(
        lambda pq: Rational(*pq)
    ),
    finite.map(Float),
    st.sampled_from([S.Zero, S.Half, Rational(1, 3), Float("0.1", 50)]),
)


@given(numbers, finite)
def test_float_operand_orders_as_its_float(a, b):
    for order in ORDERS:
        assert order(a, b) is order(a, Float(b))


@given(numbers, finite)
def test_reflected_float_operand_orders_as_its_float(a, b):
    for order in ORDERS:
        assert order(b, a) is order(Float(b), a)


def test_nonfinite_and_symbolic_operands():
    assert (Integer(1) < float("inf")) is S.true
    assert (Integer(1) > float("-inf")) is S.true
    assert (pi < 3.5) is S.true
