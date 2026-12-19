"""``equals``' self-consistency proof solves the difference for each surd
inside ``try: ... except NotImplementedError: pass``; an unsolvable
equation leaves the difference undecided rather than raising (reached from
``solve``'s ``is_constant`` filter of equations free of the symbol)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "solve(ff((-7)**(pi/3 + z), tan(-z**2/2)), x)",
    "(ff((-7)**(1 + pi/3), -tan(S(1)/2)) - 1).equals(0)",
    "ff((-7)**(z + pi/3), -tan(z**2/2)).is_constant()",
    "(ff(2**(1 + pi/3), 3) - 1).equals(0)",
    "(sqrt(2)*sqrt(3) - sqrt(6)).equals(0)",
]


@pytest.mark.parametrize("source", CASES)
def test_equals_surd(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), z=module.Symbol("z"))
        try:
            v = eval(source, ns)
            return "ok", module.srepr(v) if isinstance(v, module.Basic) else repr(v)
        except Exception as e:  # noqa: BLE001 - compare the error
            return "err", type(e).__name__

    expected = sympy_reference.expected_value(
        ("test_equals_surd", source), lambda: run(sympy)
    )
    assert run(sympy_bela) == tuple(expected)
