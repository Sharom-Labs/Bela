import pytest
from sympy_bela.sympy import Product, Symbol


def test_product_constructor():
    x = Symbol("x")
    product = Product(x, (x, 1, 3))
    assert isinstance(product, Product)
    assert product.doit() == 6
    with pytest.raises(ValueError, match="requires values for lower and upper bounds"):
        Product(x, x)
