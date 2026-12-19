"""The fuzzer's oracle certificates (hunt 15) reject incorrect results
without consulting the producer."""

import pytest
import sympy as s

from just.fuzzing.hunt15_hunt.cert import (
    Wrong,
    assumption_certificate,
    polynomial_certificate,
    radical_certificate,
)


def test_polynomial_system_rejects_missing_root_even_with_zero_residual():
    case = {
        "op": "solve_poly_system",
        "model": "graph",
        "a": [0, 1],
        "b": [-1, 1],
        "c": 1,
        "d": 0,
    }
    with pytest.raises(Wrong, match="complete root set"):
        polynomial_certificate(case, ((s.Integer(1), s.Integer(1)),))


def test_groebner_rejects_proper_overideal_even_if_methods_agree():
    case = {
        "op": "groebner",
        "model": "multiple",
        "a": [0, 1],
        "b": [-1, 1],
        "c": 0,
        "d": 0,
        "order": "lex",
    }
    x, y = s.symbols("x y")
    radical_basis = [x**2 - x, y**2 - 1]
    with pytest.raises(Wrong, match="quotient dimension 4 != 8"):
        polynomial_certificate(case, (radical_basis, radical_basis))


def test_assumption_certificate_rejects_wrong_quadrant():
    case = {"op": "ask", "model": "cos", "args": [7, 10], "fact": "negative"}
    with pytest.raises(Wrong, match="expected True"):
        assumption_certificate(case, False)


def test_radical_certificate_rejects_nonzero_field_residual():
    case = {"op": "radsimp", "nums": [1, 1], "roots": [2], "power": 1}
    with pytest.raises(Wrong, match="nonzero exact field residual"):
        radical_certificate(case, 1 + s.sqrt(2))


def test_recognition_certificate_detects_tiny_imaginary_error():
    case = {
        "op": "nsimplify",
        "model": "tiny",
        "nums": [1],
        "imaginary": True,
        "digits": 40,
    }
    with pytest.raises(Wrong, match="certified error squared"):
        radical_certificate(case, s.S.One)
