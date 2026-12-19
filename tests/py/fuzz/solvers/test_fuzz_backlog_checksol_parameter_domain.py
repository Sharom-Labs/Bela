"""A positivity heuristic must not discard a domain-conditional power root."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from support.references.parametric_checksol_reference import (
    reference_parametric_checksol,
)
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import outcome

DATA = json.loads(
    (Path(__file__).parent / "data/parametric_checksol_domain.json").read_text()
)
CASES = {row["id"]: row for row in DATA["cases"]}


@pytest.mark.parametrize("ident", CASES)
def test_complete_conditional_roots_match_domain_preserving_source_algorithm(ident):
    row = CASES[ident]
    source = build(row["case"]["desc"], S)
    native = build(row["case"]["desc"], R)
    assert S.srepr(source) == R.srepr(native)
    S.core.cache.clear_cache()
    assert outcome(row["case"], S) == row["sympy"]
    S.core.cache.clear_cache()
    with reference_parametric_checksol() as hits:
        reviewed = outcome(row["case"], S)
    assert hits == row["hits"]
    assert reviewed == row["reviewed"]
    actual = tuple(outcome(row["case"], R))
    assert actual == corrected(
        ("checksol.parameter-domain", ident), tuple(row["sympy"])
    )
    assert actual == tuple(reviewed)
    S.core.cache.clear_cache()
    assert outcome(row["case"], S) == row["sympy"]


@pytest.mark.parametrize("ident", CASES)
@pytest.mark.parametrize("module", [S, R], ids=["Source", "Native"])
def test_negative_integer_domain_has_exact_roots_in_complete_returned_candidates(
    ident, module
):
    row = CASES[ident]
    expression = build(row["case"]["desc"], module)
    x = next(s for s in expression.free_symbols if str(s) == "x")
    k = next(s for s in expression.free_symbols if str(s) == "k")
    if module is S:
        with reference_parametric_checksol():
            roots = module.solve(expression, x)
    else:
        roots = module.solve(expression, x)
    assert len(roots) == 1
    n = module.Symbol("n", integer=True, negative=True)
    # Exact proof on an entire assumption-valid domain, not numerical sampling
    # or an invented positive assumption on the original k.
    root = roots[0].subs(k, n)
    assert root == (module.pi / 2 if ident == "original" else 0)
    assert expression.subs(k, n).subs(x, root) == 0
    for value in [-1, -2, -3, -4, -7, -20, -100]:
        assert expression.subs(k, value).subs(x, roots[0].subs(k, value)) == 0


@pytest.mark.parametrize("module", [S, R], ids=["Source", "Native"])
def test_checksol_is_unknown_not_false_and_true_illegal_candidates_still_fail(module):
    x = module.Symbol("x")
    k = module.Symbol("k", integer=True)
    equation = x ** module.sqrt(-k)
    root = 0 ** (1 / module.sqrt(-k))
    if module is S:
        with reference_parametric_checksol() as hits:
            assert module.checksol(equation, {x: root}) is None
            assert module.checksol(equation, {x: 0}) is None
        assert len(hits) == 2
        with pytest.raises(TypeError, match="Invalid NaN comparison"):
            module.checksol(equation, {x: root})
    else:
        assert module.checksol(equation, {x: root}) is None
        assert module.checksol(equation, {x: 0}) is None
    assert module.checksol(equation, {x: 1}) is False
    assert module.checksol(equation.subs(k, -1), {x: 0}) is True
    assert module.checksol(equation, {x: module.nan}) is False


def test_native_known_nonpositive_exponents_still_reject_zero():
    x = R.Symbol("x")
    positive_k = R.Symbol("k", integer=True, positive=True)
    for exponent in [-1, R.I, R.sqrt(-positive_k)]:
        assert R.checksol(x**exponent, {x: 0}) is False
