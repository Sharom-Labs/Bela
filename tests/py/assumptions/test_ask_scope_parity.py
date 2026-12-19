"""Pinned SymPy 1.14 results when symbol and explicit context disagree."""

import pytest
from sympy_bela.sympy import Q, Symbol, ask
from sympy_bela.sympy.assumptions.assume import AssumptionsContext


@pytest.mark.parametrize(
    ("symbol", "premises", "expected"),
    [
        ({"positive": True}, lambda x: (~Q.real(x),), (1, 1, 1, 0, 1, 0, 0)),
        ({"positive": True}, lambda x: (~Q.nonzero(x),), (1, 1, 1, 0, 1, 0, 0)),
        (
            {"infinite": True},
            lambda x: (Q.nonzero(x), Q.complex(x), ~Q.positive(x)),
            (0, 0, 0, 0, 0, 0, 1),
        ),
        ({"infinite": True}, lambda x: (Q.nonzero(x),), (0, 0, 0, 0, 0, 0, 1)),
    ],
)
def test_symbol_context_shortcut_parity(symbol, premises, expected):
    x = Symbol("x", **symbol)
    context = AssumptionsContext(premises(x))
    queries = (Q.complex, Q.real, Q.nonzero, Q.zero, Q.positive, Q.negative, Q.infinite)
    for query, value in zip(queries, expected, strict=True):
        assert ask(query(x), context=context) is bool(value)
