"""The receiver of a method call in Rust: a method call binds tighter than a
minus sign, and integers have no root."""

from sympy_bela.sympy import Float, Rational, Symbol, rust_code, sqrt


def test_negative_literal_has_brackets():
    x = Symbol("x")
    assert rust_code((-2) ** x) == "(-2.0_f64).powf(x)"
    assert rust_code(Float(-2.5) ** x) == "(-2.5_f64).powf(x)"
    assert rust_code(Float(2.5) ** x) == "2.5_f64.powf(x)"


def test_root_of_an_integer_symbol_is_of_a_float():
    n = Symbol("n", integer=True)
    m = Symbol("m", integer=True)
    x = Symbol("x")
    assert rust_code(sqrt(n)) == "(n as f64).sqrt()"
    assert rust_code(1 / sqrt(n)) == "(n as f64).sqrt().recip()"
    assert rust_code(n ** Rational(1, 3)) == "(n as f64).cbrt()"
    assert rust_code(n**x) == "(n as f64).powf(x)"
    assert rust_code(sqrt(m + n)) == "((m + n) as f64).sqrt()"
