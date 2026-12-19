"""xreplace reconstructs Derivative through its constructor, even unevaluated."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "source,replacements",
    [
        ("Derivative(f(x,y),(x,1),(y,2))", "{y:x}"),
        ("Derivative(f(x,y),(x,2),(y,1))", "{x:y}"),
        ("Derivative(f(x,y,z),x,y,z)", "{z:x}"),
        ("Derivative(f(x),x)", "{x:x+y}"),
        ("Derivative(f(x),(x,n))", "{n:-1}"),
        ("Derivative(f(x),(x,n))", "{n:0}"),
        ("Derivative(f(x),(x,n))", "{n:2}"),
        ("Derivative(f(x),x)", "{f(x):Derivative(f(x),x)}"),
    ],
)
def test_derivative_xreplace_constructor(source, replacements):
    def run(module):
        ns = vars(module).copy()
        ns.update(zip("xyz", module.symbols("x y z")))
        ns["n"] = module.Symbol("n", integer=True)
        ns["f"] = module.Function("f")
        try:
            e = eval(source, ns)
            return module.srepr(e.xreplace(eval(replacements, ns)))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "ERR " + type(error).__name__

    assert run(sympy_bela) == run(sympy)


def test_subs_of_colliding_derivative_variables():
    def run(module):
        x, y = module.symbols("x y")
        f = module.Function("f")
        a = module.Subs(module.Derivative(f(x, y), (x, 1), (y, 2)), (x, y), (0, 0))
        b = module.Subs(module.Derivative(f(x, y), (x, 2), (y, 1)), (x, y), (0, 0))
        return a == b

    assert run(sympy) is True
    assert run(sympy_bela) is True
