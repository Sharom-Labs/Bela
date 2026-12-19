"""The native Rust corpus is beyond both SymPy-compatible dialects."""

import json
from pathlib import Path

import pytest

CORPUS = (
    Path(__file__).resolve().parents[3]
    / "crates/bela-assumptions-checked/testdata/exp_order.json"
)


CASES = json.loads(CORPUS.read_text(encoding="utf-8"))


def ask_exp_order(lib, case):
    subjects = (lib.S.Zero, *lib.symbols("x y z w", real=True))

    def make(row, exponential=False):
        i, offset, j, other_offset, strict = row
        lhs, rhs = subjects[i] + offset, subjects[j] + other_offset
        if exponential:
            lhs, rhs = lib.exp(lhs), lib.exp(rhs)
        return (lib.Lt if strict else lib.Le)(lhs, rhs, evaluate=False)

    query = make(case["query"], exponential=True)
    premises = lib.And(*(make(row) for row in case["premises"]))
    return lib.ask(query, premises)


@pytest.fixture(scope="module")
def exp_order_references(stored_reference_store, request):
    def refresh():
        import sympy

        assert sympy.__version__ == "1.14.0"
        return [ask_exp_order(sympy, case) for case in CASES]

    return stored_reference_store.expected(
        "SymPy ask of an exponential ordering given each block of linear premises",
        {"cases": CASES},
        refresh,
        test=request.node.nodeid,
    )


@pytest.mark.parametrize("index", range(len(CASES)), ids=lambda index: f"case{index}")
def test_exp_order_stays_unknown_in_sympy_dialect(index, exp_order_references):
    import sympy_bela.sympy as sympy_bela

    case = CASES[index]
    assert exp_order_references[index] is None, case
    assert ask_exp_order(sympy_bela, case) is None, case
