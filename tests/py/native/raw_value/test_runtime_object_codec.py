"""Owned Lark payloads and qualified class metadata in the shared codec."""

import pytest

lark = pytest.importorskip("lark")


def test_both_adapters_symbol_prime():
    from sympy_bela.sympy import Symbol
    from sympy_bela.sympy.parsing.latex.lark.transformer import TransformToSymPyExpr

    args = [Symbol("x"), lark.Token("PRIMES", "''")]
    assert str(TransformToSymPyExpr().symbol_prime(args)) == "x''"
