"""Repeated monomial coefficients use overloaded addition, not Add."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

SOURCES = [
    "(r+1)*AccumBounds(-1,1)",
    "(AccumBounds(-1,1)+k)*(n-1)",
    "(r+1)*AccumBounds(-oo,oo)",
    "(r+1)*AccumBounds(0,oo)",
    "(r+1)*AccumBounds(-oo,0)",
    "(r+1)*AccumBounds(0,1)",
    "(r+1)*AccumBounds(1,2)",
    "(r+1)*AccumBounds(-2,-1)",
    "x*(r+1)*AccumBounds(-1,1)+1",
    "(r+1)*AccumBounds(-1,1)/(x**2+1)",
    "AccumBounds(-1,1)/(x**2+1)",
    "AccumBounds(1,2)/(x**2+1)",
    "AccumBounds(-1,1)/(p+1)",
    "(r+1)*AccumBounds(-1,1)/(p+1)",
    "Add(Float(1)*x,Float(-1)*x,evaluate=False)",
    "Add(Float(1)*x,Float(2)*x,evaluate=False)",
]


# r*AccumBounds(0, oo) is nan at r = 0, so it isn't known to be real and the
# sum stays held. SymPy makes it an end of the other bounds.
R = "Symbol('r', real=True)"
UP = "AccumulationBounds(Integer(0), oo)"
DOWN = "AccumulationBounds(-oo, Integer(0))"
HELD = {
    "(r+1)*AccumBounds(0,oo)": (
        f"AccumulationBounds(Mul({R}, {UP}), oo)",
        f"Add(Mul({R}, {UP}), {UP})",
    ),
    "(r+1)*AccumBounds(-oo,0)": (
        f"AccumulationBounds(-oo, Mul({R}, {DOWN}))",
        f"Add(Mul({R}, {DOWN}), {DOWN})",
    ),
}


@pytest.mark.parametrize("source", SOURCES)
@pytest.mark.parametrize(
    "operation",
    [
        "expand(E)",
        "Poly(E,x)",
        "Poly(E,x).as_expr()",
        "Poly(E,x).all_coeffs()",
        "apart(E,x)",
        "apart(E,x,full=True).doit()",
        "utils.dict_from_expr(E)",
        "utils.dict_from_expr(E,x)",
        "utils.parallel_dict_from_expr([E],x)",
    ],
)
def test_polynomial_coefficient_add_dispatch(source, operation, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            r=module.Symbol("r", real=True),
            k=module.Symbol("k", integer=True),
            n=module.Symbol("n", integer=True, nonnegative=True),
            p=module.Symbol("p", positive=True),
        )
        ns["utils"] = importlib.import_module(module.__name__ + ".polys.polyutils")

        def normalized(value):
            if isinstance(value, dict):
                return [(normalized(k), normalized(v)) for k, v in value.items()]
            if isinstance(value, (list, tuple)):
                return [normalized(v) for v in value]
            if isinstance(value, (module.Basic, module.Poly)):
                return module.srepr(value)
            return type(value).__name__, repr(value)

        try:
            ns["E"] = eval(source, ns)
            value = eval(operation, ns)
            return "ok", normalized(value)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        (
            "test_polynomial_coefficient_add_dispatch",
            source,
            operation,
        ),
        lambda: run(sympy),
    )
    if source in HELD:
        # docs/known-differences/accumulation-bounds-with-bounds-for-ends.md
        nested, held = HELD[source]
        status, value = expected
        swap = lambda v: v.replace(nested, held) if isinstance(v, str) else v  # noqa: E731
        value = [swap(v) for v in value] if isinstance(value, list) else swap(value)
        expected = status, value
    assert run(sympy_bela) == expected, (source, operation)
