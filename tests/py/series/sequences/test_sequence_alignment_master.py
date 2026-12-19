"""PR #29030: align periodic indices and unify bound variables before combining."""

import json
import random
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as s

CASES = json.loads(
    Path(__file__)
    .with_name("data")
    .joinpath("sequence_alignment_master.json")
    .read_text()
)


def outcome(module, row):
    namespace = dict(vars(module))
    namespace["n"], namespace["m"], namespace["k"] = module.symbols(
        "n m k", integer=True
    )
    lhs = eval(row["lhs"], namespace)
    rhs = eval(row["rhs"], namespace)
    try:
        result = lhs + rhs if row["op"] == "add" else lhs * rhs
        return {
            "value": str(result),
            "class": type(result).__name__,
            "coefficients": [str(result.coeff(point)) for point in row["points"]],
        }
    except (TypeError, ValueError, IndexError, NotImplementedError) as error:
        return {"error": [type(error).__name__, str(error)]}


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_exact_original_and_master_outcomes(row):
    assert outcome(sympy, row) == row["sympy114"]
    assert outcome(s, row) == row["master"]


@pytest.mark.parametrize("seed", range(40))
@pytest.mark.parametrize("operation", ["add", "mul"])
def test_coefficients_equal_independent_termwise_operation(seed, operation):
    rng = random.Random(seed)
    n, m = s.symbols("n m", integer=True)
    lhs = s.SeqPer(
        tuple(n + rng.randrange(-7, 8) for _ in range(rng.randrange(1, 6))),
        (n, -s.oo if seed & 1 else -3, 7),
    )
    rhs = s.SeqPer(
        tuple(m + rng.randrange(-7, 8) for _ in range(rng.randrange(1, 6))),
        (m, -s.oo if seed & 2 else -1, 9),
    )
    result = lhs + rhs if operation == "add" else lhs * rhs
    for point in range(-1, 8):
        a, b = lhs.coeff(point), rhs.coeff(point)
        assert result.coeff(point) == (a + b if operation == "add" else a * b)


def test_unknown_alignment_stays_unevaluated():
    n = s.Symbol("n")
    lhs = s.SeqPer((1, 2), (n, 0, s.oo))
    rhs = s.SeqPer((4, 5), (n, s.Rational(1, 2), 8))
    assert isinstance(lhs + rhs, s.SeqAdd)
    assert isinstance(lhs * rhs, s.SeqMul)
