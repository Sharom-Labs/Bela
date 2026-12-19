"""Implicit Order variables follow the host set before canonicalizing args.

Campaign 4's essential-exponential nseries case depends on that traversal;
explicitly supplied variables must retain their requested leading-term order.
"""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("names", ["x y", "a b", "alpha beta", "u v"])
@pytest.mark.parametrize(
    "source",
    [
        "O(exp(y/x))",
        "O(Float('1.2')*exp(y/x), x)",
        "O(exp(y/x), x, y)",
        "O(exp(y/x), x).contains(O(x**3, x))",
        "(x**x + exp(y/x + Float('0.1'))).nseries(x, 0, 3)",
    ],
)
def test_same_as_live_reference(names, source):
    def run(M):
        importlib.import_module(M.__name__ + ".core.cache").clear_cache()
        x, y = M.symbols(names)
        ns = {"x": x, "y": y, "O": M.O, "exp": M.exp, "Float": M.Float}
        try:
            return ("ok", M.srepr(eval(source, ns)))
        except Exception as error:  # noqa: BLE001 - compare the complete error
            return (type(error).__name__, str(error))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("count", [3, 4, 5, 8])
@pytest.mark.parametrize("prefix", ["x", "v", "alpha"])
def test_implicit_order_with_larger_free_symbol_sets(count, prefix):
    def run(M):
        importlib.import_module(M.__name__ + ".core.cache").clear_cache()
        symbols = M.symbols(" ".join(f"{prefix}{i}" for i in range(count)))
        argument = M.Mul(*symbols[1:]) / symbols[0]
        return M.srepr(M.O(M.exp(argument)))

    assert run(sympy_bela) == run(sympy)
