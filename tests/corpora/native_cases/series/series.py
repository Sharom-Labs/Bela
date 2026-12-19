"""Reviewed shared-API cases: series."""

from _native_case_types import (
    E,
)

CASES = [
    ("residue", [E("1/x"), E("x"), 0], {}),
    ("residue", [E("1/(x**2 + 1)"), E("x"), E("I")], {}),
    ("residue", ["exp(1/x)", "x", "0"], {}),
    ("Order.removeO", [E("O(x**2)")], {}),
    ("Order.getO", [E("O(x**2)")], {}),
    ("Limit.doit", [E("Limit(sin(x)/x, x, 0)")], {}),
    ("Limit.doit", [E("Limit(1/x, x, 0, '-')")], {}),
    ("Limit.doit", [E("Limit(Integral(x, (x, 0, y))/y**2, y, oo)")], {"deep": False}),
    ("SeqFormula.expand", [E("SeqFormula((n + 1)**2, (n, 0, 5))")], {}),
    ("SeqFormula.expand", [E("SeqFormula(x*(n + 1), (n, 0, oo))")], {"mul": False}),
]
