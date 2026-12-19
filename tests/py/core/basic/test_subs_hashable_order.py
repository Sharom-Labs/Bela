"""Basic.compare uses Subs' variable-independent content, not public args."""

import itertools

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

SOURCES = [
    "Subs(f(x),x,0)",
    "Subs(f(y),y,0)",
    "Subs(f(x),x,y)",
    "Subs(f(y),y,x)",
    "Subs(f(x,y),x,0)",
    "Subs(f(x,y),y,0)",
    "Subs(f(x),(x,z),(0,1))",
    "Subs(f(x),(x,z),(0,2))",
    "Subs(Derivative(f(x,y),x,evaluate=False),x,0)",
    "Subs(Derivative(f(x,y),y,evaluate=False),y,0)",
]


def namespace(module):
    ns = vars(module).copy()
    ns.update(zip("xyz", module.symbols("x y z")))
    ns["f"] = module.Function("f")
    return ns


@pytest.mark.parametrize("left,right", list(itertools.product(SOURCES, repeat=2)))
def test_subs_compare_hashable_content(left, right):
    def run(module):
        ns = namespace(module)
        a, b = eval(left, ns), eval(right, ns)
        try:
            c = a.compare(b)
            return (c > 0) - (c < 0)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "ERR", type(error).__name__

    assert run(sympy_bela) == run(sympy)
