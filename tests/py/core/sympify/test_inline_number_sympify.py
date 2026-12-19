"""`S(a)` and `sympify(a)` of a Python `int` or `float`.

A bare call converts the number without binding the call; the result must
be the one the bound call (any keyword argument) makes.
"""

from hypothesis import given
from hypothesis import strategies as st

from sympy_bela.sympy import S, sympify

plain = st.one_of(
    st.integers(-(10**40), 10**40),
    st.floats(allow_nan=False),
    st.sampled_from([0, 1, -1, 0.0, -0.0, float("inf"), float("-inf")]),
)


def same(a, b):
    return type(a) is type(b) and a == b and repr(a) == repr(b)


@given(plain)
def test_bare_call_is_the_bound_call(a):
    bound = sympify(a, strict=False)
    assert same(S(a), bound)
    assert same(sympify(a), bound)


def test_nan():
    assert S(float("nan")) is sympify(float("nan"), strict=False)


def test_bool_is_not_a_number():
    assert S(True) is sympify(True, strict=False)
