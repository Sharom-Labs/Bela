"""``StrPrinter._print_RootSum`` and ``_print_ComplexRootOf`` call
``_print_Add(expr, order='lex')``: only the polynomial's own terms are in
lex order; nested sums (an exponent such as ``6.28 - 2*y``) print in the
printer's order."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome


def outcome(module, source):
    ns = public(module)
    for name in ("x", "y", "z", "w"):
        ns[name] = module.Symbol(name)
    try:
        value = eval(source, ns)
        return " | ".join(
            [
                str(value),
                module.sstr(value, order="lex"),
                module.sstr(value, order="old"),
            ]
        )
    except Exception as error:  # noqa: BLE001 - compare the error
        return f"ERR {type(error).__name__}"


@pytest.mark.parametrize(
    "source",
    [
        "RootSum(w**2*y**2 + exp(Float('6.28318') - 2*y), Lambda(z, z*log(z + x)), w)",
        "RootSum(w**3 + (y + 1)**(x - 3*y + 2)*w + y - x, Lambda(z, z*exp(z)), w)",
        "RootSum(w**2 + y*w + exp(1 - y), Lambda(z, z*log(z)), w)",
        "CRootOf(x**5 + (Float('0.5') - y)*x + 1, 0)",
        "CRootOf(x**5 + 2*x**3*(y - 3)**2 + 1, 1)",
    ],
)
def test_nested_terms_keep_printer_order(source, sympy_reference):
    expected = expected_outcome(sympy_reference, source, lambda: outcome(sympy, source))
    assert outcome(sympy_bela, source) == expected
