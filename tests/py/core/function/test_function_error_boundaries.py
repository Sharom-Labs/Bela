"""Function evaluation errors escape non-Function API boundaries too."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import adopted_expected, load_adoptions
from module_namespace import public

SHARED_ADOPTIONS = load_adoptions("shared_kernel_alias_adoptions.json")
# erfi(I) = 0.8427...*I, and erfi(-I) = -erfi(I).
VALUES = {
    "0/erfi(I)": "Integer(0)",
    "0/erfi(-I)": "Integer(0)",
    "(1/erfi(I)).is_finite": "True",
    "(1/erfi(-I)).is_finite": "True",
    "(1/erfi(I)).is_imaginary": "True",
    "diff(x/erfi(-I),x)": "Mul(Integer(-1), Pow(erfi(I), Integer(-1)))",
    "srepr(0/erfi(I))": "Integer(0)",
}


@pytest.mark.parametrize(
    "source",
    [
        "factor(asinh(x-(1+A)))",
        "apart(tan(x-(1+A)),x)",
        "factor(asinh(x-(1+B)))",
        "apart(tan(x-(1+B)),x)",
        "0/erfi(I)",
        "0/erfi(-I)",
        "(1/erfi(I)).is_finite",
        "(1/erfi(-I)).is_finite",
        "(1/erfi(I)).is_imaginary",
        "diff(x/erfi(-I),x)",
        "srepr(0/erfi(I))",
        "simplify(1+Max(x,tan(1)))",
        "simplify(x*Min(tan(1),x))",
        "simplify(Max(0,binomial(nan,x)))",
        "solve(Max(x,cos(1)),x)",
        'N(Max(1,Abs(assoc_legendre(Float("3.14159"),1,-1)))*x,50)',
        "0/erf(I)",
        "0/erfi(1)",
        "factor(asinh(x-1))",
    ],
)
def test_function_error_boundaries(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            A=module.Symbol("A", commutative=False),
            B=module.Symbol("B", commutative=False),
        )
        try:
            value = eval(source, ns)
            result = "ok", value if isinstance(value, str) else module.srepr(value)
        except Exception as error:  # noqa: BLE001 - compare the error
            result = "err", type(error).__name__
        # No stale evaluation slot may poison the next call on this thread.
        return result, module.Integer(2).is_finite, module.srepr(module.sin(0))

    expected = sympy_reference.expected_value(
        (
            "test_function_error_boundaries",
            source,
        ),
        lambda: run(sympy),
    )
    if source in SHARED_ADOPTIONS:
        outcome, finite, zero = expected
        old = "ERR " + outcome[1] if outcome[0] == "err" else outcome[1]
        corrected = adopted_expected(SHARED_ADOPTIONS, source, old)
        expected = (("ok", corrected), finite, zero)
    if source in VALUES:
        # SymPy recurses without end for arg(erfi(I)) = pi/2.
        assert expected[0] == ("err", "RecursionError")
        expected = (("ok", VALUES[source]), *expected[1:])
    assert run(sympy_bela) == expected, source
