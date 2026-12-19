"""The exception the native polynomial view raises (the view itself, its
methods and `PolynomialRoot` are engine operations in ``sympy_bela._sympy_bela``)."""


class NotPolynomial(ValueError):
    """The expression is not a polynomial in the requested variables."""


NotPolynomial.__module__ = "sympy_bela"
