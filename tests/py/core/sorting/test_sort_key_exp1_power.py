"""`Expr.sort_key` keys `E**e` as `Function("exp")(e)`, an undefined function
that doesn't evaluate: an unevaluated `E**1` or `E**log(y)` sorts as the
function `exp`, not as `E` or `y` (differential fuzzer: `parse_expr('E**1*x',
evaluate=False)`)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "parse_expr('E**1*x', evaluate=False)",
    "parse_expr('x*E**1', evaluate=False)",
    "Mul(Pow(E, 1, evaluate=False), x, evaluate=False)",
    "Mul(Pow(E, log(y), evaluate=False), x, evaluate=False)",
    "Mul(Pow(E, 0, evaluate=False), x, evaluate=False)",
    "Mul(Pow(E, I*pi, evaluate=False), x, evaluate=False)",
    "Mul(Pow(E, log(2), evaluate=False), x, evaluate=False)",
    "Add(Pow(E, 1, evaluate=False), x, evaluate=False)",
    "Add(Pow(E, log(y), evaluate=False), x, y, evaluate=False)",
    "Mul(exp(x), y, sin(x), evaluate=False)",
    "str(sorted([Pow(E, 1, evaluate=False), x, exp(2), E, exp(x), Pow(E, log(x), evaluate=False)], key=default_sort_key))",
    "x*exp(x) + y*exp(2) + E",
    "latex(Mul(Pow(E, 1, evaluate=False), x, evaluate=False))",
    "str(Mul(Pow(E, 1, evaluate=False), x, evaluate=False))",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"))
    try:
        v = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    return v if isinstance(v, str) else M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
