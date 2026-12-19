"""Exact convolution certificates use independent Python Fraction arithmetic."""

import ast
import json
import random
from fractions import Fraction
from pathlib import Path

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.discrete.convolutions import convolution, convolution_int


def sequences():
    cases = [
        ([1, 0], [1, 1]),
        ([0, 0], [1, 2]),
        ([0] * 6, [0] * 5),
        (
            [0, 1, 0, Fraction(-1, 6), 0, Fraction(1, 120)],
            [1, 0, Fraction(-1, 2), 0, Fraction(1, 24), 0],
        ),
        ([Fraction(2, 3), 0], [Fraction(-7, 5), 1, 0]),
    ]
    rng = random.Random(30439)
    for _ in range(12):
        left = [
            Fraction(rng.randrange(-6, 7), rng.choice([1, 2, 3, 5]))
            for _ in range(rng.randrange(2, 9))
        ]
        right = [
            Fraction(rng.randrange(-6, 7), rng.choice([1, 2, 3, 5]))
            for _ in range(rng.randrange(2, 9))
        ]
        left[0] = Fraction(0)
        cases.append((left, right))
    return cases


def exact_coefficients(left, right, cycle):
    coefficients = [Fraction(0) for _ in range(len(left) + len(right) - 1)]
    for i, a in enumerate(left):
        for j, b in enumerate(right):
            coefficients[i + j] += Fraction(a) * Fraction(b)
    if cycle:
        folded = [Fraction(0) for _ in range(cycle)]
        for i, coefficient in enumerate(coefficients):
            folded[i % cycle] += coefficient
        return folded
    return coefficients


def represented(sequence, representation):
    result = []
    for i, value in enumerate(sequence):
        value = Fraction(value)
        if value.denominator == 1 and (
            representation == "python" or (representation == "mixed" and i % 2)
        ):
            result.append(value.numerator)
        else:
            result.append(s.Rational(value.numerator, value.denominator))
    return result


@pytest.mark.parametrize("left,right", sequences())
@pytest.mark.parametrize("representation", ["python", "symbolic", "mixed"])
@pytest.mark.parametrize("cycle", [0, 1, 3, 17])
def test_exact_rational_coefficients_and_sequence_length(
    left, right, representation, cycle
):
    result = convolution(
        represented(left, representation),
        represented(right, representation),
        cycle=cycle,
    )
    expected = exact_coefficients(left, right, cycle)
    assert len(result) == len(expected)
    assert all(isinstance(value, (int, s.Rational)) for value in result)
    assert [
        Fraction(value)
        if isinstance(value, int)
        else Fraction(int(value.p), int(value.q))
        for value in result
    ] == expected


def test_direct_integer_primitive_keeps_its_trimmed_polynomial_contract():
    # Only the sequence-level dispatcher restores trailing zeros. Do not
    # change the public packed-integer polynomial primitive incidentally.
    assert convolution_int([1, 0], [1, 1]) == [1, 1]


@pytest.mark.parametrize("left,right", [([], [1]), ([1], []), ([], [])])
def test_empty_sequence_error_is_unchanged(left, right):
    with pytest.raises(ValueError):
        convolution(left, right)


ADOPTIONS = json.loads(
    Path(__file__).with_name("convolution_master_adoptions.json").read_text()
)["adoptions"]


@pytest.mark.parametrize("descriptor", sorted(ADOPTIONS))
def test_original_adopted_descriptors_have_independent_certificates(descriptor):
    call = ast.parse(descriptor, mode="eval").body
    fraction_namespace = {"Rational": Fraction, "__builtins__": {}}
    left, right = [
        eval(
            compile(ast.Expression(argument), "<convolution coefficient>", "eval"),
            fraction_namespace,
        )
        for argument in call.args
    ]
    cycle = next(
        (ast.literal_eval(kw.value) for kw in call.keywords if kw.arg == "cycle"), 0
    )
    native_namespace = {"Rational": s.Rational, "convolution": convolution}
    if not left or not right:
        # Empty rational sequences must not acquire spurious coefficients
        # merely because symbolic integers selected the old FFT fallback.
        with pytest.raises(ValueError):
            eval(descriptor, native_namespace)
        return
    expected = exact_coefficients(left, right, cycle)
    actual = eval(descriptor, native_namespace)
    assert all(isinstance(value, (int, s.Rational)) for value in actual)
    assert [
        Fraction(value)
        if isinstance(value, int)
        else Fraction(int(value.p), int(value.q))
        for value in actual
    ] == expected
