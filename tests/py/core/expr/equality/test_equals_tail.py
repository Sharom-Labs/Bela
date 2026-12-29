"""Where the native ``equals`` proof stops short (a noncommutative
difference of commutative symbols, free symbols that are not symbols),
``equals`` continues SymPy's own algorithm on SymPy's difference
``factor_terms(simplify(a - b), radical=True)``; it never decides from
``(a - b).expand().is_zero``, which SymPy does not compute."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "(F(x)*F(y)).equals(F(y)*F(x))",
    "(F(x)*F(y)).equals(F(y)*F(x), failing_expression=True)",
    "(F(x)*F(y) + F(y)*F(x)).equals(2*F(x)*F(y))",
    "F(x).equals(F(x) + 1)",
    "(2*F(x)).equals(F(x) + F(x))",
    "(F(x)*(1 + x)).equals(F(x) + x*F(x))",
    "(F(x)*(sin(x)**2 + cos(x)**2)).equals(F(x))",
    "(F(x)*(sin(x)**2 + cos(x)**2) + x).equals(F(x) + x, failing_expression=True)",
    "A[x].equals(A[x] + 1)",
    "(A[x]*(A[x] + 1)).equals(A[x]**2 + A[x])",
    "(A[x]*(A[x] + y)).equals(A[x]**2)",
    "(A[x]*(A[x] + y)).equals(A[x]**2, failing_expression=True)",
    "(sin(A[x])**2 + cos(A[x])**2).equals(1)",
    "(sin(A[x])**2 + cos(A[y])**2).equals(1)",
    "(sin(A[x])**2 + cos(A[y])**2).equals(1, failing_expression=True)",
]


@pytest.mark.parametrize("source", CASES)
def test_equals_tail(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            F=module.Function("F", commutative=False),
            A=module.IndexedBase("A"),
        )
        try:
            v = eval(source, ns)
            return "ok", module.srepr(v) if isinstance(v, module.Basic) else repr(v)
        except Exception as e:  # noqa: BLE001 - compare the error
            return "err", type(e).__name__

    expected = sympy_reference.expected_value(
        ("test_equals_tail", source), lambda: run(sympy)
    )
    assert run(sympy_bela) == tuple(expected)


def test_a_float_in_front_of_a_fraction_ends():
    # Each simplification took a number out of the factor that was left.
    S = sympy_bela
    z = 1 - 2 / (1 - S.Float("0.2") * S.sqrt(S.I))
    assert z.equals(1) is False
    assert abs(S.N(S.polylog(2, z)) - S.polylog(2, S.N(z))) < 1e-12
