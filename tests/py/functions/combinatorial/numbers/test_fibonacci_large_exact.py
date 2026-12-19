"""Large exact Fibonacci indices must not walk every preceding integer."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "index", [0, 1, 2, 3, 16, 249, 250, 251, 1000, 10000, 100000, 2**20]
)
@pytest.mark.parametrize("sign", [-1, 1])
@pytest.mark.parametrize("function", ["fibonacci", "lucas"])
def test_large_integer_sequence(function, sign, index):
    n = sign * index
    # Compare every bit without decimal formatting (large indices exceed
    # Python's intentional integer-string digit limit).
    assert int(getattr(sympy_bela, function)(n)) == int(getattr(sympy, function)(n))


def test_large_fibonacci_in_symbolic_assumptions(sympy_reference):
    def run(module):
        x, y, z = module.symbols("x y z")
        k = module.Symbol("k", integer=True)
        p = module.Symbol("p", positive=True)
        value = (
            -(k**x - (p - y))
            + module.floor(x * z)
            - module.Rational(1, 2)
            + module.fibonacci(4**10)
            + 12
        )
        names = [
            "zero",
            "nonzero",
            "positive",
            "negative",
            "nonnegative",
            "nonpositive",
            "extended_real",
            "real",
            "imaginary",
            "complex",
            "finite",
            "infinite",
            "integer",
            "rational",
            "irrational",
            "algebraic",
            "transcendental",
            "even",
            "odd",
            "prime",
            "composite",
            "commutative",
            "number",
            "extended_positive",
            "extended_negative",
        ]
        return [getattr(value, "is_" + name) for name in names]

    expected = sympy_reference.expected_value(
        ("test_large_fibonacci_in_symbolic_assumptions",), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected
