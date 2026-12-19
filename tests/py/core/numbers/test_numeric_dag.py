"""Numerical DAG memoization must preserve precision and per-call options."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "(sqrt(2) + sqrt(3))**7/(sqrt(2) + sqrt(3))**3",
    "(sqrt(2) - sqrt(3))**5 + (sqrt(2) + sqrt(3))**5",
    "sqrt(2) - Rational(1414213562373095, 10**15)",
    "(sin(sqrt(2)) + cos(sqrt(3)))**5/(sin(sqrt(2)) + cos(sqrt(3)))**2",
    "atan(sqrt(3))/3 + log(2)*exp(Rational(1, 3))",
    "re((1 + I)*exp(I/3)) + im((1 + I)*exp(I/3))",
    "(CRootOf(x**5 - x - 1, 0) + 1)**3/(CRootOf(x**5 - x - 1, 0) + 1)",
]


def evaluate(module, source, digits, **options):
    ns = {
        name: getattr(module, name)
        for name in (
            "sqrt",
            "Rational",
            "CRootOf",
            "Symbol",
            "sin",
            "cos",
            "atan",
            "log",
            "exp",
            "re",
            "im",
            "I",
        )
    }
    ns["x"] = module.Symbol("x")
    expression = eval(source, ns)
    result = expression.evalf(digits, **options)
    # Keep exact structure and binary Float payloads in the comparison.
    floats = sorted((value._mpf_, value._prec) for value in result.atoms(module.Float))
    return module.srepr(result), floats


@pytest.mark.parametrize("source", CASES)
@pytest.mark.parametrize("digits", [2, 15, 50])
@pytest.mark.parametrize(
    "options", [{}, {"maxn": 80}, {"chop": True}, {"strict": True}]
)
def test_numeric_dag_matches_live_sympy(source, digits, options):
    assert evaluate(sympy_bela, source, digits, **options) == evaluate(
        sympy, source, digits, **options
    )


def test_substitutions_and_precision_do_not_leak_between_calls():
    for module in (sympy_bela, sympy):
        x = module.Symbol("x")
        expression = (x + module.sqrt(2)) ** 3
        results = [
            module.srepr(expression.evalf(n, subs={x: value}))
            for n, value in [(15, 1), (50, 2), (2, -1), (15, 1)]
        ]
        if module is sympy_bela:
            expected = results
        else:
            assert results == expected


@pytest.mark.parametrize("source", CASES)
@pytest.mark.parametrize("prec", [2, 53, 167])
def test_direct_numeric_dag_matches_live_sympy(source, prec):
    def direct(module):
        namespace = {
            name: getattr(module, name)
            for name in (
                "sqrt",
                "Rational",
                "CRootOf",
                "sin",
                "cos",
                "atan",
                "log",
                "exp",
                "re",
                "im",
                "I",
            )
        }
        namespace["x"] = module.Symbol("x")
        value = eval(source, namespace)._eval_evalf(prec)
        if value is None:
            return None
        return module.srepr(value), sorted(
            (f._mpf_, f._prec) for f in value.atoms(module.Float)
        )

    assert direct(sympy_bela) == direct(sympy)
