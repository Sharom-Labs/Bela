"""Limit has no commutativity; evaluated AssocOps have instance slots."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "body,point", [("1/x", "0"), ("tan(x)+oo", "pi/2"), ("sin(x)", "oo")]
)
@pytest.mark.parametrize("reverse", [False, True])
def test_limit_arithmetic_commutativity(body, point, reverse):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        ns["L"] = eval(f"Limit({body},x,{point})", ns)
        expressions = [
            "L",
            "-L",
            "Mul(-1,L)",
            "L+1",
            "1-L",
            "oo-L",
            "oo+L",
            "-oo-L",
            "-oo+L",
        ]
        if reverse:
            expressions.reverse()
        values = []
        for code in expressions:
            e = eval(code, ns)
            values.append(
                (
                    module.srepr(e),
                    e.is_commutative,
                    e.is_extended_real,
                    e.is_finite,
                    e.is_infinite,
                )
            )
        raw = -ns["L"]
        evaluated = module.Mul(-1, ns["L"])
        values.append(
            (
                raw == evaluated,
                hash(raw) == hash(evaluated),
                raw.is_commutative,
                evaluated.is_commutative,
            )
        )
        return values

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("body", ["tan(x)+oo", "-tan(x)-oo", "tan(x)", "sin(x)+oo"])
def test_nonfinite_range_limit_endpoints(body):
    def run(module):
        from importlib import import_module

        util = import_module(module.__name__ + ".calculus.util")
        ns = public(module)
        x = ns["x"] = module.Symbol("x")
        try:
            return module.srepr(util.function_range(eval(body, ns), x, module.S.Reals))
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__

    assert run(sympy_bela) == run(sympy)
