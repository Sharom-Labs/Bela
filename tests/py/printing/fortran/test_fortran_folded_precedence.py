"""Parentheses must use the function's printed numeric form, not its old head."""

import math
import re
import shutil
import subprocess

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.printing.fortran import FCodePrinter
from sympy_bela.sympy.printing.precedence import PRECEDENCE


def folded_functions():
    first = s.Float("1.265344399150595")
    half = s.Float("0.5")
    fifth = s.Float("0.2")
    return [
        (s.sin(first - half * s.pi), math.sin(1.265344399150595 - 0.5 * math.pi)),
        (s.cos(half * s.pi + fifth), math.cos(0.5 * math.pi + 0.2)),
        (s.tan(half * s.pi + fifth), math.tan(0.5 * math.pi + 0.2)),
        (s.log(s.Float("0.25") * s.pi), math.log(0.25 * math.pi)),
    ]


def emitted_arithmetic(code):
    # For this real numeric subset, Python and Fortran give exponentiation
    # higher precedence than unary minus. Translate only Fortran's double
    # literal exponent marker; retain every operator and parenthesis.
    return eval(re.sub(r"([\d.])[dD]([+-]?\d+)", r"\1e\2", code), {"__builtins__": {}})


@pytest.mark.parametrize("base,value", folded_functions())
@pytest.mark.parametrize("exponent", [2, 3, 4, -1, -2])
def test_folded_negative_function_power_preserves_computed_value(base, value, exponent):
    expression = s.Pow(base, exponent, evaluate=False)
    code = s.fcode(expression, standard=95, source_format="free")
    assert "(-" in code
    assert math.isclose(
        emitted_arithmetic(code), value**exponent, rel_tol=2e-14, abs_tol=1e-14
    )


@pytest.mark.parametrize("base,value", folded_functions())
@pytest.mark.parametrize("strict", [False, True])
def test_public_parenthesize_uses_folded_function_precedence(base, value, strict):
    printer = FCodePrinter({"standard": 95, "source_format": "free"})
    code = printer.parenthesize(base, PRECEDENCE["Pow"], strict=strict)
    assert code.startswith("(-") and code.endswith(")")
    assert math.isclose(emitted_arithmetic(code), value, rel_tol=2e-14)


@pytest.mark.parametrize("base,value", folded_functions())
def test_folded_function_in_exponent_and_product(base, value):
    x = s.Symbol("x")
    code = s.fcode(s.Pow(x, base, evaluate=False), standard=95, source_format="free")
    assert "**(-" in code
    product = s.fcode(s.Mul(x, base, evaluate=False), standard=95, source_format="free")
    assert "*(-" in product


def test_positive_and_complex_function_calls_keep_atomic_grouping():
    printer = FCodePrinter({"standard": 95, "source_format": "free"})
    positive = s.sin(s.Float("0.2") * s.pi)
    code = printer.parenthesize(positive, PRECEDENCE["Pow"])
    assert not code.startswith("(")
    assert math.isclose(
        emitted_arithmetic(code), math.sin(0.2 * math.pi), rel_tol=2e-14
    )
    complex_call = printer.parenthesize(s.acoth(s.Rational(1, 2)), PRECEDENCE["Pow"])
    assert complex_call.startswith("cmplx(")


def test_numeric_folding_callback_error_does_not_leak():
    class RejectFloat(s.Function):
        @classmethod
        def eval(cls, argument):
            if argument.is_Float:
                raise ValueError("folding probe")

    printer = FCodePrinter({"standard": 95, "source_format": "free"})
    with pytest.raises(ValueError, match="folding probe"):
        printer.parenthesize(RejectFloat(s.pi), PRECEDENCE["Pow"])
    assert printer.parenthesize(s.Integer(2), PRECEDENCE["Pow"]) == "2"


def test_integer_modulo_is_not_coerced_during_parenthesization(tmp_path):
    compiler = shutil.which("gfortran")
    if compiler is None:
        pytest.skip("gfortran is not installed")

    class Int64Printer(FCodePrinter):
        def _print_Integer(self, expression):
            return f"{int(expression)}_8"

    printer = Int64Printer({"standard": 95, "source_format": "free"})
    x = s.Symbol("x", integer=True)
    code = printer.doprint(2 * s.Mod(x, 3))
    assert "modulo(x, 3_8)" in code
    assert "1.0d0*x" not in code
    source = tmp_path / "integer_modulo.f90"
    executable = tmp_path / "integer_modulo.exe"
    source.write_text(
        "program verify\ninteger(kind=8) :: x\nx = 1152921504606846977_8\n"
        f"print '(I0)', {code}\nend program verify\n"
    )
    subprocess.run(
        [compiler, "-std=f2008", str(source), "-o", str(executable)],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )
    result = subprocess.run(
        [str(executable)],
        check=True,
        capture_output=True,
        text=True,
        timeout=10,
    )
    assert int(result.stdout) == 2 * ((2**60 + 1) % 3)


def test_compiled_fortran_numeric_results(tmp_path):
    compiler = shutil.which("gfortran")
    if compiler is None:
        pytest.skip("gfortran is not installed")
    expressions = [
        (s.Pow(base, exponent, evaluate=False), value**exponent)
        for base, value in folded_functions()
        for exponent in [2, 3, 4, -1, -2]
    ]
    lines = ["program verify", "implicit none"]
    for expression, _ in expressions:
        code = s.fcode(expression, standard=95, source_format="free")
        lines.append(f"print '(ES25.16E3)', {code}")
    lines.append("end program verify")
    source = tmp_path / "folded_precedence.f90"
    executable = tmp_path / "folded_precedence.exe"
    source.write_text("\n".join(lines) + "\n")
    subprocess.run(
        [compiler, "-std=f2008", str(source), "-o", str(executable)],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )
    result = subprocess.run(
        [str(executable)],
        check=True,
        capture_output=True,
        text=True,
        timeout=10,
    )
    values = [float(line) for line in result.stdout.splitlines()]
    assert len(values) == len(expressions)
    for actual, (_, expected) in zip(values, expressions, strict=True):
        assert math.isclose(actual, expected, rel_tol=2e-14, abs_tol=1e-14)
