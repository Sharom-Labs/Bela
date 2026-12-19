"""pdsolve result types and classify_pde coefficient metadata vs SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy.solvers.pde import classify_pde as sympy_classify_pde
from sympy_bela.sympy.solvers.pde import classify_pde, pdsolve


@pytest.mark.parametrize("hint", ("default", "all", "all_Integral"))
def test_pde_result_types(hint):
    x, y = sympy_bela.symbols("x y")
    f = sympy_bela.Function("f")(x, y)
    result = pdsolve(f.diff(x) + f.diff(y), hint=hint)
    if hint == "default":
        assert isinstance(result, sympy_bela.Equality)
    else:
        assert isinstance(result, dict)
        assert type(result["order"]) is int
        assert all(
            isinstance(value, (sympy_bela.Basic, str, int, BaseException, type(None)))
            for value in result.values()
        )


def test_pde_caller_function():
    x, y = sympy_bela.symbols("x y")
    f = sympy_bela.Function("f")(x, y)
    g = sympy_bela.Function("G")
    result = pdsolve(f.diff(x) + f.diff(y), solvefun=g)
    assert "G(" in str(result) and "F(" not in str(result)


def pde_metadata(value):
    """Compare classification coefficients, not SymPy's matcher bookkeeping.

    The existing bela API has coefficient-name keys; SymPy additionally
    exposes Wild objects and references to those keys. The migration retains
    bela' public metadata shape in BOTH adapters.
    """
    if not isinstance(value, dict):
        return value
    result = {k: value[k] for k in ("order", "default", "ordered_hints") if k in value}
    for hint in value.get("ordered_hints", ()):
        match = value[hint]
        coefficients = {}
        for name in ("b", "c", "d", "e"):
            if name in match:
                v = match[name]
                if getattr(v, "is_Wild", False):
                    v = match[v]
            else:
                key = next(k for k in match if str(k) == name + "_")
                v = match[key]
            coefficients[name] = str(v)
        result[hint] = coefficients
    return result


@pytest.mark.parametrize(
    "source",
    [
        "Derivative(f(x,y),x)+Derivative(f(x,y),y)",
        "Derivative(f(x,y),x)-f(x,y)",
        "x*Derivative(f(x,y),x)+y*Derivative(f(x,y),y)",
        "Derivative(f(x,y),x)+Derivative(f(x,y),y)-1",
    ],
)
@pytest.mark.parametrize("dictionary", [False, True])
@pytest.mark.parametrize("prep", [False, True])
def test_pde_classification_and_metadata(source, dictionary, prep):
    expected = sympy_classify_pde(
        sympy.sympify(source), sympy.sympify("f(x,y)"), dict=dictionary, prep=prep
    )
    actual = classify_pde(
        sympy_bela.sympify(source), sympy_bela.sympify("f(x,y)"), dict=dictionary, prep=prep
    )
    assert pde_metadata(actual) == pde_metadata(expected)
    if dictionary:
        assert all(
            set(actual[h]) == {"b", "c", "d", "e"}
            for h in actual.get("ordered_hints", ())
        )
