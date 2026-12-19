"""#28335 changes valid tensor notation, not the underlying quantum product.

The current target is 1.14; explicit state-product separators remain valid.
"""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "text",
    [
        "TensorProduct(JzKet(1, 1), JzKet(1, 0))",
        "TensorProduct(Ket('a'), Ket('b'))",
        "TensorProduct(Bra('a'), Bra('b'))",
        "TensorProduct(Ket('a'), Bra('b'))",
        "TensorProduct(Operator('A'), Operator('B'))",
        "TensorProduct(Ket('a'), Operator('B'))",
    ],
)
def test_valid_tensor_product_display_matches_current_target(text):
    results = []
    for m in [sympy_bela, sympy]:
        q = importlib.import_module(m.__name__ + ".physics.quantum")
        spin = importlib.import_module(m.__name__ + ".physics.quantum.spin")
        expression = eval(text, vars(q) | vars(spin))
        results.append(
            (
                str(expression),
                m.srepr(expression),
                m.pretty(expression, use_unicode=False),
                m.pretty(expression, use_unicode=True),
                m.latex(expression),
            )
        )
    assert results[0] == results[1]
