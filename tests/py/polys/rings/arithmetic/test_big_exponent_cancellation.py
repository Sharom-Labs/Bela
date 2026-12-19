"""`cancel` in a sparse ring whose monomials don't fit machine words.

SymPy's `sring` monomials are Python ints, so `PolyElement.cancel` answers
whenever its GCD takes a shortcut (a zero or single-term side, or
deflation to small degrees) however large the exponents are. Its other GCDs
evaluate generators at integers or build dense lists of the full degree and
don't finish, so those inputs aren't compared here. SymPy's outcomes come
from the reference-only cache; bela always runs live."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

EXPONENTS = [2**24, 2**24 + 1, 2**63, 2**64 - 1, 2**64, 2**64 + 1, 3**50]

SOURCES = [
    "cancel((x**N + x)/x)",
    "cancel((exp(N)*y + exp(1)*x)/(x*exp(2)))",
    "cancel((x**N*y + x*sin(y) + Float('1.5')*x)/(x*y))",
    "cancel((x**(2*N) - 1)/(x**N - 1))",
    "cancel((x**(2*N) - y**2)/(x**N*y + y**2))",
    "cancel((I*x**(N + 1) + x*y)/(x**2*y))",
    "cancel((x**(-N) + 1/x)*x**2)",
    "cancel((x**(N/2) + sqrt(x))/x)",
    "cancel((Rational(1, 3)*x**N + Rational(2, 5)*x)/(Rational(7, 2)*x**3))",
    "cancel((x**N + y)/(x**N*y))",
    "cancel(x**N*y/(x**(N - 1)*y**2))",
    "cancel((x**N - x**N*y)/(2*x**(N + 1)))",
    "simplify((x**N*y + y)/(x*y) + exp(N)/x)",
    "Matrix([[1/x, x], [x**N, 1]]).det()",
    "together(1/x + x**N)",
    "factor_terms(x**N + x)",
]


def run(module, source, exponent):
    ns = public(module)
    ns.update(x=module.Symbol("x"), y=module.Symbol("y"), N=module.Integer(exponent))
    try:
        return "ok", module.srepr(eval(source, ns))
    except Exception as error:  # noqa: BLE001 - compare the error
        return "err", type(error).__name__


@pytest.mark.parametrize("exponent", EXPONENTS)
@pytest.mark.parametrize("source", SOURCES)
def test_big_exponent_cancellation(source, exponent, sympy_reference):
    expected = sympy_reference.expected_value(
        ("test_big_exponent_cancellation", source, exponent),
        lambda: run(sympy, source, exponent),
    )
    assert run(sympy_bela, source, exponent) == expected, (source, exponent)


# Differential-fuzzer rows: simplify, rref and det cancel against monomial
# or ground denominators in rings with E**(2**64 + 1) or x**(2**64 + 1).
FUZZ_ROWS = [
    "simplify((I*(y/k)*(c + x) + (r/x)**Piecewise((w, Gt(EulerGamma, x)), (Integer(18446744073709551617), True)) - c)*o)",
    "simplify((y + Float('-2.5'))/x/((y/z)*(Rational(7, 3)*y)*exp(Integer(18446744073709551617))) + x + sqrt(Rational(2, 3) + q) + y*p)",
    "simplify((1 + r/k + y - oo)*((k + Rational(1, 3))*(atan(x)/exp(Integer(18446744073709551617)))*(x**-2 + 0/m)))",
    "simplify(Piecewise((-m, Eq(-7*z, x + y)), (laguerre(p, x), True)) + x**Integer(18446744073709551617)/(Integer(18446744073709551617) + Float('1.0')) + (y/x)/Abs(Float('0.5', 5)) + acos(12/k))",
    "simplify(sqrt(root(Float('0.5', 30), x)) + 2 + (A**B + y*Float('2.0e+10', 30) + k**Integer(18446744073709551617))/((-7*x*y)*(k + p)))",
    "Matrix(3, 3, [z/m, 0, 2, exp(Integer(18446744073709551617)), Integer(18446744073709551617), 5, 2, 2, 0]).rref()",
    "Matrix(3, 3, [y/e, y + x, 0, x**Integer(18446744073709551617), 1, oo - 1, Float('2.0e+10')/Integer(18446744073709551617), 2, z*k]).det()",
    "simplify((1/pi - exp(Integer(18446744073709551617)))*-1*(Integer(18446744073709551617)*z*E + log(5))*(hermite(1**z, 3 + r + y) + k**2))",
    "simplify(hermite(4*p, sqrt(m))**Piecewise((-1, Le(k + c, x/o)), (EulerGamma*z, True)) + x - z + atan2(y, Integer(18446744073709551617)) + exp(Integer(18446744073709551617)) + exp(-1)**-2)",
]


def run_row(module, source):
    S = module.Symbol
    ns = public(module)
    ns.update(
        x=S("x"),
        y=S("y"),
        z=S("z"),
        k=S("k", integer=True),
        o=S("o", odd=True),
        c=S("c", complex=True, finite=True),
        r=S("r", real=True),
        w=S("w", nonzero=True),
        p=S("p", positive=True),
        q=S("q", rational=True),
        m=S("m", integer=True, nonnegative=True),
        e=S("e", even=True),
        A=S("A", commutative=False),
        B=S("B", commutative=False),
    )
    try:
        return "ok", module.srepr(eval(source, ns))
    except Exception as error:  # noqa: BLE001 - compare the error
        return "err", type(error).__name__


@pytest.mark.parametrize("source", FUZZ_ROWS)
def test_big_exponent_fuzz_rows(source, sympy_reference):
    expected = sympy_reference.expected_value(
        ("test_big_exponent_fuzz_rows", source),
        lambda: run_row(sympy, source),
    )
    assert run_row(sympy_bela, source) == expected, source
