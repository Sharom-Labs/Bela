"""mpmath's ``_hyp1f1`` compares ``mag(z) >= 7``; for a nan argument the
magnitude is nan and the comparison is false, so the series is summed
(hermite(n, nan) is nan rather than raising MemoryError; fuzz 1286:4453).
"""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "hermite(Rational(1, 2), nan).evalf()",
    "hermite(Rational(1, 2), nan).evalf(2)",
    "hermite(Float('0.123'), nan).n(15)",
    "hermite(Rational(1, 3), nan).evalf(30)",
    "hermite(Float('2.5'), Float('0.5')).evalf()",
    "str(hermite(x, nan).is_constant())",
    "str((6*hermite(x, nan) - 2).equals(0))",
    "str((LambertW(100) - 12 - x*hermite(x, nan)).equals(0))",
    "Matrix(3, 3, [1, 0, hermite(x, nan), 0, 1, 2, x, 6, LambertW(100)]).rref()[0]",
    "hyper([Rational(1, 4)], [Rational(3, 2)], nan).evalf()",
    "hyper([Rational(1, 4)], [Rational(3, 2)], 100).evalf()",
    "hyper([Rational(1, 4)], [Rational(3, 2)], -100).evalf()",
    "hyper([Rational(1, 4)], [Rational(3, 2)], oo).evalf()",
]


def run(module, source):
    ns = public(module)
    ns["x"] = module.Symbol("x")
    try:
        value = eval(source, ns)
        if isinstance(value, str):
            return "ok", value
        return "ok", module.srepr(value)
    except Exception as error:  # noqa: BLE001 - compare the error
        return "err", type(error).__name__


@pytest.mark.parametrize("source", CASES)
def test_hyp1f1_nan_magnitude(source, sympy_reference):
    expected = sympy_reference.expected_value(
        ("test_hyp1f1_nan_magnitude", source),
        lambda: run(sympy, source),
    )
    if source.endswith(".rref()[0]"):
        # The last pivot contains hermite(x, nan), which has no value: nobody
        # can say that it isn't zero, as SymPy does.
        assert expected[0] == "ok"
        expected = "err", "ValueError"
    assert run(sympy_bela, source) == expected, source
