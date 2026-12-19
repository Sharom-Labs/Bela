"""_mask_nc tests the property, not the optimistic scalar fast path."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


def namespace(module):
    ns = public(module)
    ns.update(
        x=module.Symbol("x"),
        y=module.Symbol("y"),
        B=module.Symbol("B", commutative=False),
    )
    return ns


@pytest.mark.parametrize(
    "source",
    [
        "true",
        "false",
        "Tuple(1,true)",
        "Eq(x,y)",
        "B",
        "x+B",
        "Piecewise((0,x),(1,True))",
        "B+Piecewise((0,x),(1,True))",
        "B-Piecewise((0,Ne(x,0)),(1,True))",
        "B+Piecewise((0,x>0),(1,True))",
        "B+Piecewise((B,x),(1,True))",
    ],
)
def test_mask_nc_unknown_commutativity(source):
    def run(module):
        mask = importlib.import_module(module.__name__ + ".core.exprtools")._mask_nc
        expr, replacements, nc_symbols = mask(eval(source, namespace(module)))
        # Remove module-local Dummy indices, retaining their names and facts.
        names = {
            d: module.Symbol(d.name, commutative=d.is_commutative) for d in replacements
        }
        return (
            module.srepr(expr.xreplace(names)),
            sorted(
                (d.name, d.is_commutative, module.srepr(value))
                for d, value in replacements.items()
            ),
            [module.srepr(names.get(d, d)) for d in nc_symbols],
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("condition", ["x", "Ne(x,0)", "x>0"])
@pytest.mark.parametrize("source", ["B+value", "B-value", "B*value", "value"])
@pytest.mark.parametrize("operation", ["factor", "factor_nc"])
def test_piecewise_factor_masking(condition, source, operation):
    def run(module):
        ns = namespace(module)
        ns["value"] = eval("Piecewise((0," + condition + "),(1,True))", ns)
        try:
            result = getattr(module, operation)(eval(source, ns))
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
