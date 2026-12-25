"""Finite Floats have unbounded exponents, independent of working precision."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        "coth(exp_polar(2/Float('1e-20',5)))",
        "tanh(exp(Float('1e20')))",
        "tanh(-exp(Float('1e20')))",
        "Integer(2)**exp(Float('2e10')**2)",
        "Integer(2)**exp(Integer(2**64+1)*Float('1.0',30))",
        "Integer(2)**(Float('2e10')**Integer(2**64+1))",
        "Float('-2')**(Float('2e10')**Integer(2**64+1))",
        "Float('0.5')**(2**64+1)",
        "Float('-2.5',30)**(2**64+1)",
        "Float('2.5',30)**(-(2**64+1))",
        "Float(2)**(2**63-1)",
        "Float(2)**(2**64+1)",
        "Float(2)**(-(2**64+1))",
        "exp(Float('2e10')**2)",
        "exp(-Float('2e10')**2)",
        "exp(Float('1e-20',5)**-1)",
        "erfc(Float('2e10'))",
        "root(2,Float('1e-20',60))",
        "cosh(Float('1e20'))",
        "sinh(Float('-1e20'))",
        "exp(erfi(Float(50)))",
        "Float('1.2345e10000000000000000000000000000000000000000')",
        "Float('1.2345e-10000000000000000000000000000000000000000')",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "lambda v: srepr(v)",
        "lambda v: str(v)",
        "lambda v: v._mpf_",
        "lambda v: srepr(v.evalf(12))",
        "lambda v: srepr(v+1)",
        "lambda v: srepr(Float(v._mpf_,30))",
        "lambda v: (v.is_zero,v.is_positive,v.is_negative,float(v))",
    ],
)
def test_float_wide_exponent_roundtrip(source, operation, sympy_reference):
    def run(module):
        env = public(module)
        try:
            value = eval(source, env)
            return "ok", eval(operation, env)(value)
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = sympy_reference.expected_value(
        (
            "test_float_wide_exponent_roundtrip",
            source,
            operation,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (source, operation)


@pytest.mark.parametrize("head,sign", [(sympy_bela.cosh, 1), (sympy_bela.sinh, -1)])
def test_float_tower_beyond_reduction_budget_stays_symbolic(head, sign):
    M = sympy_bela
    argument = M.exp(M.Float("1e20"))
    value = head(sign * argument)
    assert value.has(head, argument) and not value.is_Float
    assert value.evalf(12).has(head)
    assert (1 + value).has(head)
    assert str(value) and M.srepr(value)
    with pytest.raises(AttributeError):
        _ = value._mpf_
    with pytest.raises(TypeError):
        float(value)


def test_parse_expr_keeps_the_tiny_float_nonzero():
    from sympy_bela.sympy.parsing.sympy_parser import parse_expr

    result = parse_expr(
        "tan(sin(7.10414690881377e-30370322717341*x0) - 9183346819072.0)"
    )
    tiny = [v for v in result.atoms(sympy_bela.Float) if v.is_positive]
    assert len(tiny) == 1
    # Independent Decimal log2 conversion at 95 and 180 digits both give
    # the same nearest-even 53-bit result; this also pins the binary exponent.
    assert tiny[0]._mpf_ == (0, 1021004977565537, -100888028285578, 50)
    assert tiny[0]._prec == 53


@pytest.mark.parametrize(
    "sign, expected",
    [
        (1, (0, 8397566546952171, 33219280948873623478703194294893901758597, 53)),
        (-1, (0, 5434362604102169, -33219280948873623478703194294893901758699, 53)),
    ],
)
def test_scientific_exponent_does_not_determine_float_precision(sign, expected):
    value = sympy_bela.Float(f"3e{sign * 10**40:+}")
    assert value._prec == 53
    assert value._mpf_ == expected
