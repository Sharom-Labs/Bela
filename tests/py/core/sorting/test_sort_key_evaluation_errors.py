"""Numeric coefficient sorting must propagate errors and never cache failure.

SymPy's outcomes (including the error names compared) come from the
reference-only cache; bela always runs live."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from relational_parameter_adoptions import relational_parameter_expected


@pytest.mark.parametrize(
    "expression",
    [
        'hermite(Float("2.0e10",30),1)+1',
        'hermite(Float("2.0e10",5),1)-1',
        'hermite(Float("2.0e10",30),-1)+1',
        "hermite(x,1)+1",
        "hermite(3,1)+1",
        "exp_polar(oo*I)+1",
        "Sum(1/k,(k,1,oo))+1",
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "cancel(e)",
        "default_sort_key(e)",
        "e.sort_key()",
        "e.as_ordered_terms()",
        "signsimp(e)",
    ],
)
def test_sort_key_evaluation_error(expression, operation, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), k=module.Symbol("k", integer=True))
        ns["e"] = eval(expression, ns)
        results = []
        for _ in range(2):
            try:
                eval(operation, ns)
                results.append("ok")
            except Exception as error:  # noqa: BLE001 - compare the error
                results.append(type(error).__name__)
            # A caught error must neither leak nor cache an incomplete key.
            assert module.Integer(2).is_finite is True
        return results

    expected = sympy_reference.expected_value(
        (expression, operation), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected, (expression, operation)


@pytest.mark.parametrize(
    "source",
    [
        'simplify_logic(Ne(1,legendre(Float("2.0e10"),x)))',
        'simplify(1-chebyshevt(Abs(Piecewise((k,Ge(y,x)),(Float("2.0e10"),True))),Rational(-5,6)))',
        'solveset(legendre(Float("2.0e10",30),100)+EulerGamma+x**Rational(1,3),x)',
    ],
)
def test_sort_key_numeric_failure_callers(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            k=module.Symbol("k", integer=True),
        )
        try:
            return "ok", module.srepr(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(source, lambda: run(sympy))
    # #30589: symbolic relational zero proofs no longer request invalid
    # numerical parameter samples. Sorting's own error contract is unchanged.
    expected = relational_parameter_expected(
        ("sort_key_numeric_failure_callers", source), expected
    )
    assert run(sympy_bela) == expected, source
