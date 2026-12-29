"""What the tests of `sympy_bela.sage` share. Import this first."""

import cmath

import pytest

pytest.importorskip("sage.all", reason="needs SageMath")

from sage.all import CC, SR, ComplexField, forget

FIELD = ComplexField(100)


def number(expression, **values):
    """A complex number; variables are given by name."""
    expression = SR(expression)
    values = {
        v: FIELD(values[str(v)]) for v in expression.variables() if str(v) in values
    }
    return complex(CC(expression.subs(values).n(100) if values else expression.n(100)))


def close(a, b, tolerance=1e-10):
    a, b = complex(a), complex(b)
    return cmath.isfinite(a) and abs(a - b) <= tolerance * max(1, abs(a), abs(b))


def same(a, b, points=({},), tolerance=1e-10):
    """Whether two expressions have equal values at all points."""
    return all(
        close(number(a, **point), number(b, **point), tolerance) for point in points
    )


@pytest.fixture
def bela():
    """`algorithm="bela"`, with nothing assumed before and after."""
    import sympy_bela.sage

    forget()
    sympy_bela.sage.enable()
    yield {"algorithm": "bela"}
    sympy_bela.sage.disable()
    forget()
