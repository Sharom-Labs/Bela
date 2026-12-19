"""Add collects a product's coefficient with ``s._new_rawargs(c, *s.args)``.

The raw product keeps that order. When the term has numbers of its own
(``-(F*Mul(-1, I**(3/2)))`` collects as ``-F`` times ``Mul(-1, I**(3/2))``)
the result is ``Mul(-F, -1, I**(3/2))``, not a product with its numbers
sorted together (fuzz 1277:13887).
"""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

TERMS = [
    "(I*Float('2.0e+10', 60))**Rational(-1, 2)",
    "(I*Float('2.0e+10'))**Rational(-1, 2)",
    "(I*Float('3.5'))**Rational(-1, 2)",
    "(2*I)**Rational(-1, 2)",
    "(I*Float('2.0'))**Rational(1, 2)",
    "Mul(Float(2), Mul(-1, x, evaluate=False), evaluate=False)",
    "Mul(Float(-2), Mul(3, y, evaluate=False), evaluate=False)",
    "Mul(Rational(1, 2), Mul(-1, sqrt(2), evaluate=False), evaluate=False)",
]

OPERATIONS = [
    "srepr(x - T)",
    "srepr(x + T)",
    "srepr(Add(x, -T))",
    "srepr(Add(y, 2*T))",
    "str(x - T)",
    "[srepr(a) for a in (x - T).args]",
    "[srepr(a) for a in Mul.make_args((x - T).args[-1])]",
    "(x - T) == Add(x, -T)",
    "srepr((x - T).subs(x, 1))",
    "srepr((x - T) - x)",
]


def run(module, term, operation):
    ns = public(module)
    ns.update(x=module.Symbol("x"), y=module.Symbol("y"))
    try:
        ns["T"] = eval(term, ns)
        return "ok", repr(eval(operation, ns))
    except Exception as error:  # noqa: BLE001 - compare the error
        return "err", type(error).__name__


@pytest.mark.parametrize("term", TERMS)
@pytest.mark.parametrize("operation", OPERATIONS)
def test_add_rawargs_order(term, operation, sympy_reference):
    expected = sympy_reference.expected_value(
        ("test_add_rawargs_order", term, operation),
        lambda: run(sympy, term, operation),
    )
    assert run(sympy_bela, term, operation) == expected, (term, operation)
