"""``_denest_pow`` reads ``glogb.args[0]`` when ``expand_log(log(b))`` is
not a product: an atom (``nan`` for ``tan(12)*AccumBounds(-1, 1)``) has no
arguments, and SymPy raises IndexError. Nothing is taken out of an atom now."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "limit(-besseli(Abs(m), sin(x)*tan(12)), x, -oo, '+')",
    "limit(besseli(m, sin(x)*tan(12)), x, -oo, '+')",
    "limit(besseli(2, sin(x)*tan(12)), x, -oo, '+')",
    "limit(besselj(m, sin(x)*2), x, oo)",
    "powdenest((tan(12)*AccumBounds(-1, 1))**(-m))",
    "powsimp(Pow(tan(12)*AccumBounds(-1, 1), -m, evaluate=False))",
]

CORRECTED = {
    CASES[0]: "(-1)**(m + 1)*besseli(m, tan(12)*AccumBounds(-1, 1))",
    CASES[1]: "(-1)**m*besseli(m, tan(12)*AccumBounds(-1, 1))",
}


def names(module):
    ns = public(module)
    ns.update(x=module.Symbol("x"), m=module.Symbol("m", integer=True, nonnegative=True))
    return ns


@pytest.mark.parametrize("source", CASES)
def test_denest_pow_atomic_log(source, sympy_reference):
    def run(module):
        try:
            return "ok", module.srepr(eval(source, names(module)))
        except Exception as e:  # noqa: BLE001 - compare the error
            return "err", type(e).__name__, str(e)

    expected = sympy_reference.expected_value(
        ("test_denest_pow_atomic_log", source), lambda: run(sympy)
    )
    if source in CORRECTED:
        assert tuple(expected)[:2] == ("err", "IndexError")
        assert run(sympy_bela)[0] == "ok"
        assert str(eval(source, names(sympy_bela))) == CORRECTED[source]
        return
    assert run(sympy_bela) == tuple(expected)
