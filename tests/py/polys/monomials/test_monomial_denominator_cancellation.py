"""Monomial-denominator GCDs must not narrow sparse integer exponents."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize("exponent", [2, 7, 2**32 + 1, 2**64 + 1])
@pytest.mark.parametrize(
    "source",
    [
        "1/x-(x+2)*x**N",
        "(x**(N+2)+3*x**(N+1))/x**(N+1)",
        "(2*x**N+2)/x",
        "(Rational(1,2)*x**N+Rational(1,3))/(2*x)",
        "(-x**N-1)/(-2*x)",
        "(x**N*y**2+3*x**N*y)/(6*x**(N-1)*y)",
        "(x**N-x**N)/x",
        "(x**N+y**N)/(x*y)",
        "(x**N*y+x**(N+1))/(x**N*y)",
        "((x+1)*(x**N+2))/x",
        "(x**N+y)/(Rational(2,3)*x*y)",
        'cancel((x**N+x)/(x**N),domain="QQ")',
    ],
)
def test_monomial_denominator_cancellation(source, exponent, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"), y=module.Symbol("y"), N=module.Integer(exponent)
        )
        try:
            result = module.cancel(eval(source, ns))
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_monomial_denominator_cancellation",
            source,
            exponent,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (source, exponent)


@pytest.mark.parametrize(
    "matrix_class",
    [
        "Matrix",
        "ImmutableMatrix",
        "SparseMatrix",
        "ImmutableSparseMatrix",
    ],
)
@pytest.mark.parametrize("exponent", [2, 7, 2**32 + 1, 2**64 + 1])
def test_sparse_determinant_exponents(matrix_class, exponent, sympy_reference):
    def run(module):
        x = module.Symbol("x")
        matrix = getattr(module, matrix_class)(
            [[1 / x, 2 + x], [x ** module.Integer(exponent), 1]]
        )
        try:
            return "ok", module.srepr(matrix.det())
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_sparse_determinant_exponents",
            matrix_class,
            exponent,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (matrix_class, exponent)


@pytest.mark.parametrize("exponent", [2, 7, 2**32 + 1, 2**64 + 1])
@pytest.mark.parametrize("operation", ["cancel", "simplify"])
@pytest.mark.parametrize("source", ["(y+1)/y**N", "p/x+p**(N-2)"])
def test_monomial_cancellation_callers(source, operation, exponent, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            p=module.Symbol("p", positive=True),
            N=module.Integer(exponent),
        )
        try:
            return "ok", module.srepr(getattr(module, operation)(eval(source, ns)))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_monomial_cancellation_callers",
            source,
            operation,
            exponent,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (source, operation, exponent)


@pytest.mark.parametrize("exponent", [2, 7, 2**32 + 1, 2**64 + 1])
@pytest.mark.parametrize(
    "source",
    [
        # sring's generators come from decompose_power: x**(3/2) is the
        # cube of x**(1/2), exp(2*N*x) the 2*N-th power of exp(x).
        "(p**(1/N)*(7 - 4*p - 4*y) + 4)/(4*p**(1/N))",
        "(x*x**(1/N) + x)/x**(1/N)",
        "(x**(1 + 1/N) + x)/(2*x)",
        "(exp(2*N*x) + 1)*exp(-N*x)/2",
        "(exp(2*N*x) + exp(N*x))/exp(N*x/2)",
        "(2*exp(x) + 2*exp(N*x))/(4*exp(x))",
        "(sin(x)**N + sin(x))/(2*sin(x))",
        "(sqrt(2)*x**N + x)/x",
        "(I*x**N + x)/x",
    ],
)
def test_monomial_denominator_inferred_generators(source, exponent, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            p=module.Symbol("p", positive=True),
            N=module.Integer(exponent),
        )
        try:
            return "ok", module.srepr(module.cancel(eval(source, ns)))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        ("test_monomial_denominator_inferred_generators", source, exponent),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected, (source, exponent)
