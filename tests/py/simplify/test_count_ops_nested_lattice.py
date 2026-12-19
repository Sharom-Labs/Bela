"""Expression traversal counts nested LatticeOp nodes by arity."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "condition",
    [
        "Ne(x,-S.Half)",
        "Or(x < -S.Half,x > -S.Half)",
        "Or(x<0,y<0,z<0)",
        "And(x<0,y<0,z<0)",
        "Xor(x<0,y<0,z<0)",
        "Equivalent(x<0,y<0,z<0)",
        "Not(x<0,evaluate=False)",
        "Implies(x<0,y<0)",
        "Nand(x<0,y<0,z<0,evaluate=False)",
        "Nor(x<0,y<0,z<0,evaluate=False)",
        "logic.boolalg.Xnor(x<0,y<0,z<0,evaluate=False)",
        "ITE(x<0,y<0,z<0)",
    ],
)
@pytest.mark.parametrize(
    "parent",
    [
        "{c}",
        "Piecewise((1,{c}),(x,True))",
        'Function("f")({c})',
        "Ge(Piecewise((1,{c}),(x,True)),0)",
    ],
)
def test_count_ops_nested_lattice(condition, parent):
    def run(module):
        ns = public(module)
        ns.update(zip("xyz", module.symbols("x y z")))
        e = eval(parent.format(c=condition), ns)
        return module.count_ops(e), module.srepr(module.count_ops(e, visual=True))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("relation", ["Eq", "Ne", "Lt", "Le", "Gt", "Ge"])
@pytest.mark.parametrize("operation", ["simplify", "simplify_logic"])
def test_relational_simplification_measure(relation, operation):
    def run(module):
        x = module.Symbol("x")
        p = module.Piecewise((1, module.Ne(x, -module.S.Half)), (x, True))
        return module.srepr(getattr(module, operation)(getattr(module, relation)(p, 0)))

    assert run(sympy_bela) == run(sympy)
