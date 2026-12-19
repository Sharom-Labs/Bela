import pytest
from sympy_bela.sympy import Q, Symbol
from sympy_bela.sympy.assumptions import ask_justified


def test_ask_justified():
    x = Symbol("x")
    proof = ask_justified(Q.real(x), Q.positive(x))
    assert proof["format"] == "abacas.justification/1"
    assert proof["status"] == "proved"
    assert proof["answer"] is True
    assert proof["core"] == [0]
    assert proof["witness"] == {"x": "1"}
    assert ask_justified(Q.real(x))["status"] == "unjustified"
    with pytest.raises(TypeError, match="logical query"):
        ask_justified(x + 1)
