"""A method call binds tighter than a minus sign in Rust."""

from sympy_bela.sympy import Float, Symbol, rust_code


def test_negative_literal_has_brackets():
    x = Symbol("x")
    assert rust_code((-2) ** x) == "(-2.0_f64).powf(x)"
    assert rust_code(Float(-2.5) ** x) == "(-2.5_f64).powf(x)"
    assert rust_code(Float(2.5) ** x) == "2.5_f64.powf(x)"
