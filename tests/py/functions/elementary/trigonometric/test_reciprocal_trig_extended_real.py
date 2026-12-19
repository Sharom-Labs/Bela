"""``sec``/``csc``: ``_eval_is_extended_real`` calls the evaluated
reciprocal's own method, which numbers, symbols, ``cosh`` and AccumBounds
lack (AttributeError); and ``sec.eval``'s ``rewrite(sec)`` rewrites the
hyperbolic functions too, so such an unevaluated ``sec`` can appear."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "sec(I*y, evaluate=False).is_extended_real",
    "sec(0, evaluate=False).is_extended_real",
    # Not csc(0, evaluate=False).is_real: SymPy answers False or raises
    # AttributeError depending on its unseeded assumption-handler shuffle.
    "sec(pi/3, evaluate=False).is_extended_real",
    "csc(pi/3, evaluate=False).is_extended_real",
    "csc(I*y, evaluate=False).is_extended_real",
    "sec(acos(y), evaluate=False).is_real",
    "sec(asec(y), evaluate=False).is_real",
    "sec(oo, evaluate=False).is_finite",
    "csc(nan, evaluate=False).is_extended_real",
    "sec(y, evaluate=False).is_extended_real",
    "sec(r, evaluate=False).is_extended_real",
    "sec(pi + x - sech(r))",
    "sec(pi + x - cosh(y))",
    "sec(pi + x + sinh(y))",
    "csc(pi + x - sinh(y))",
    "csc(pi + x - csch(y))",
    "sec(pi + x - csch(y))",
    "csc(pi + x - sech(r))",
    "(sec(pi + x - sech(r)).func.__name__, sec(pi + x - sech(r)).args)",
]


@pytest.mark.parametrize("source", CASES)
def test_reciprocal_trig(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"), y=module.Symbol("y"), r=module.Symbol("r", real=True)
        )
        try:
            v = eval(source, ns)
            return "ok", module.srepr(v) if isinstance(v, module.Basic) else repr(v)
        except Exception as e:  # noqa: BLE001 - compare the error
            return "err", type(e).__name__, str(e)

    expected = sympy_reference.expected_value(
        ("test_reciprocal_trig", source), lambda: run(sympy)
    )
    assert run(sympy_bela) == tuple(expected)
