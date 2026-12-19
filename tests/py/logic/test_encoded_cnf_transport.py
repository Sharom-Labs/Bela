"""EncodedCNF consumes the native assumptions-CNF literal transport."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.assumptions.cnf import CNF, EncodedCNF


@pytest.mark.parametrize(
    "source",
    [
        "True",
        "False",
        "a",
        "a & b",
        "a | b",
        "(a | b) & (~a | c)",
        "~a & ~c & ~ITE(c,a,True)",
        "Eq(x,y)",
    ],
)
def test_append_matches_existing_clause_encoder(source):
    ns = vars(s).copy()
    ns.update(zip("abcxy", s.symbols("a b c x y")))
    proposition = eval(source, ns)
    marker = s.Symbol("already_encoded")
    actual = EncodedCNF([{1}], {marker: 1})
    expected = EncodedCNF([{1}], {marker: 1})
    expected.add_from_cnf(CNF.from_prop(proposition))
    actual.add_prop(proposition)
    assert actual.data == expected.data
    assert actual.encoding == expected.encoding
    assert actual.symbols == expected.symbols
    assert actual.encoding[marker] == 1
    assert actual.data[0] == {1}
