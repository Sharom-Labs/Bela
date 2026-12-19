"""`Expr.as_terms` sorts a set of generators: `x` and `x**1.0` have keys
neither `<` nor `==` (Integer(1) vs Float(1.0)), so the printing order of
their terms follows the set's iteration order (fuzz rows with `x**1.0`)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "p + p**Float('1.0', 5) + r",
    "(p + 0) + (p**Float('1.0', 5) + (x + r) + sqrt(x))",
    "p - q - p**Float('1.0', 60)",
    "x**Float('1.0') - x - tan(k)",
    "x**Float('1.0') + x",
    "x**Float('2.0') + x**2 + x",
    "x**Float('0.5') + sqrt(x) + y",
    "w**Float('1.0', 30) + w + x**k - z/4",
    "-n - y + y**Float('1.0', 5) + airyai(p)",
    "(x + x**Float('1.0') + r)**3",
    "1/((1 - r) - x + x**Float('1.0') + log(12) + E)",
    "y**Float('1.0') + z**Float('1.0') + y + z",
]


@pytest.mark.parametrize("source", CASES)
@pytest.mark.parametrize("how", ["srepr", "str", "latex", "ordered", "expand"])
def test_unordered_generator_terms(source, how, sympy_reference):
    def run(module):
        ns = public(module)
        for name, kw in [
            ("p", {"positive": True}),
            ("q", {"rational": True}),
            ("r", {"real": True}),
            ("k", {"integer": True}),
            ("n", {"negative": True}),
            ("w", {"nonzero": True}),
            ("x", {}),
            ("y", {}),
            ("z", {}),
        ]:
            ns[name] = module.Symbol(name, **kw)
        try:
            e = eval(source, ns)
            if how == "expand":
                return "ok", module.srepr(module.expand(e))
            if how == "ordered":
                return "ok", [module.srepr(t) for t in e.as_ordered_terms()]
            return "ok", getattr(module, how)(e)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    expected = sympy_reference.expected_value(
        ("test_unordered_generator_terms", source, how), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected, (source, how)
