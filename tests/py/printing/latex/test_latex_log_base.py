"""A held logarithm's explicit base must not disappear from its mathematics."""

import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("ln_notation", [False, True])
@pytest.mark.parametrize(
    ("base_source", "subscript"),
    [
        ("2", "2"),
        ("10", "{10}"),
        ("-2", "{-2}"),
        ("y", "y"),
        ("y+1", "{y + 1}"),
        ("Symbol('alpha')", r"{\alpha}"),
        ("Symbol('𝑏')", "𝑏"),
        ("E", "e"),
    ],
)
@pytest.mark.parametrize("exponent", [1, 2, -2])
def test_explicit_base_and_power_are_preserved(
    base_source, subscript, exponent, ln_notation
):
    x, y = sympy_bela.symbols("x y")
    base = eval(base_source, {"y": y, "Symbol": sympy_bela.Symbol, "E": sympy_bela.E})
    held = sympy_bela.log(x, base, evaluate=False)
    expression = sympy_bela.Pow(held, exponent, evaluate=False) if exponent != 1 else held
    expected = rf"\log_{subscript}{{\left(x \right)}}"
    if exponent == 2:
        expected += "^{2}"
    elif exponent == -2:
        expected = rf"\frac{{1}}{{{expected}^{{2}}}}"
    assert sympy_bela.latex(expression, ln_notation=ln_notation) == expected
    assert held.args == (x, base)


@pytest.mark.parametrize("base", [2, 3, 10, 11, 36])
@pytest.mark.parametrize("exponent", range(6))
@pytest.mark.parametrize("ln_notation", [False, True])
def test_positive_integer_power_has_independent_exact_certificate(
    base, exponent, ln_notation
):
    argument = base**exponent
    held = sympy_bela.log(argument, base, evaluate=False)
    rendered = sympy_bela.latex(held, ln_notation=ln_notation)
    # Interpret only this exact scalar TeX grammar; reject a missing base.
    # Integer exponentiation alone proves the printed logarithm's value:
    # log_b(b**k) = k for b > 1. No reference printer supplies an expectation.
    match = re.fullmatch(
        r"\\log_(?:([0-9])|\{([0-9]+)\})\{\\left\(([0-9]+) \\right\)\}",
        rendered,
    )
    assert match is not None, rendered
    printed_base = int(match[1] or match[2])
    printed_argument = int(match[3])
    assert printed_base == base > 1
    assert printed_argument == argument == printed_base**exponent
    assert held.doit() == exponent


@pytest.mark.parametrize("ln_notation", [False, True])
def test_exact_live_reference_discards_base(ln_notation):
    old = sympy.latex(sympy.log(8, 2, evaluate=False), ln_notation=ln_notation)
    assert old == (r"\ln{\left(8 \right)}" if ln_notation else r"\log{\left(8 \right)}")
    assert sympy_bela.latex(sympy_bela.log(8, 2, evaluate=False), ln_notation=ln_notation) == (
        r"\log_2{\left(8 \right)}"
    )
    # The old natural-log interpretation cannot be 3: e > 2 gives e**3 > 8.
    assert sympy_bela.log(8, 2, evaluate=False).doit() == 3


@pytest.mark.parametrize("ln_notation", [False, True])
def test_unary_log_retains_the_live_reference_form(ln_notation):
    x = sympy_bela.Symbol("x")
    reference_x = sympy.Symbol("x")
    for exponent in [1, 2, -2]:
        assert sympy_bela.latex(sympy_bela.log(x) ** exponent, ln_notation=ln_notation) == (
            sympy.latex(sympy.log(reference_x) ** exponent, ln_notation=ln_notation)
        )
