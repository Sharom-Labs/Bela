"""`a < b` (and `<=`, `>`, `>=`) of expressions.

The operators build the relational directly while the relational module
still binds bela's classes; the result must be the one the class's own
constructor (`StrictLessThan(a, b)`, ...) builds.
"""

import operator

from hypothesis import given
from hypothesis import strategies as st

from sympy_bela.sympy import (
    Float,
    GreaterThan,
    I,
    Integer,
    LessThan,
    Rational,
    StrictGreaterThan,
    StrictLessThan,
    Symbol,
    oo,
    pi,
    sqrt,
)

CLASSES = (
    (operator.lt, StrictLessThan),
    (operator.le, LessThan),
    (operator.gt, StrictGreaterThan),
    (operator.ge, GreaterThan),
)

x = Symbol("x")
p = Symbol("p", positive=True)
atoms = st.one_of(
    st.integers(-50, 50).map(Integer),
    st.tuples(st.integers(-9, 9), st.integers(1, 9)).map(lambda q: Rational(*q)),
    st.floats(-10, 10, allow_nan=False).map(Float),
    st.sampled_from([x, p, pi, oo, -oo, sqrt(2), I]),
)
expressions = st.one_of(
    atoms,
    st.tuples(atoms, atoms).map(lambda ab: ab[0] + ab[1]),
    st.tuples(atoms, atoms).map(lambda ab: ab[0] * ab[1]),
)


def outcome(f, *args):
    try:
        return f(*args)
    except TypeError as e:  # comparisons of nonreal numbers
        return (TypeError, str(e))


@given(expressions, st.one_of(expressions, st.integers(-50, 50)))
def test_operator_builds_the_class_relational(a, b):
    for op, cls in CLASSES:
        got, want = outcome(op, a, b), outcome(cls, a, b)
        assert type(got) is type(want)
        assert got == want
