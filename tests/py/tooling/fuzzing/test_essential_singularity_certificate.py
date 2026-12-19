"""Mutation audit of the jet check and separate growing-bound recognition."""

import pytest
import sympy as s

from just.fuzzing.audit16_hunt.cases import generate
from just.fuzzing.audit16_hunt.cert import essential_certificate
from just.fuzzing.audit16_hunt.essential import growing_remainder
from just.fuzzing.hunt15_hunt.cert import Unproved, Wrong

CASES = [c for c in generate() if c.get("model") == "exp" and c["op"] != "limit"]


@pytest.mark.parametrize("case", CASES)
def test_exponential_quotient_mutation_audit(case):
    x, y = s.symbols("x y")
    n = case["order"]
    pole = x if case["side"] == "+" or case["power"] % 2 == 0 else -x
    scale = s.exp(case["a"] / pole ** case["power"])
    jet = s.O(x**n)
    weak = s.O(x**n * scale)
    assert essential_certificate(s, case, 1 + jet)
    assert growing_remainder(s, case, weak)
    # Dropped/changed constant, spurious term, missing/weak remainder,
    # wrong variable or center. The weak bound is expressly not accepted.
    for mutant in (
        jet,
        2 + jet,
        1 + x + jet,
        s.S.One,
        weak,
        1 + s.O(x ** (n - 1)),
        1 + s.O(y**n),
        1 + s.O((x - 1) ** n, (x, 1)),
    ):
        with pytest.raises((Unproved, Wrong)):
            essential_certificate(s, case, mutant)
    for mutant in (
        1 + jet,
        s.O(x ** (n - 1) * scale),
        s.O(x**n / scale),
        s.O(y**n * scale, y),
        s.S.One,
    ):
        assert not growing_remainder(s, case, mutant)
