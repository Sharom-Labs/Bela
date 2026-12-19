"""Assumptions of unevaluated Pow, Mul and Add of special numbers against
SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

VALS = [
    "0",
    "S.Half",
    "1",
    "2",
    "-S.Half",
    "-1",
    "-2",
    "-2*I",
    "-I/2",
    "I/2",
    "1 + I",
    "oo",
    "-oo",
    "zoo",
    "nan",
]
FACTS = [
    "zero",
    "integer",
    "positive",
    "extended_positive",
    "finite",
    "rational",
    "real",
    "even",
    "odd",
    "nonzero",
    "extended_nonzero",
    "negative",
    "extended_real",
    "complex",
    "algebraic",
    "imaginary",
    "irrational",
    "prime",
    "composite",
    "noninteger",
]


def facts(M, op, b, e):
    ns = {"S": M.S, "I": M.I, "oo": M.oo, "zoo": M.zoo, "nan": M.nan}
    x = getattr(M, op)(eval(b, ns), eval(e, ns), evaluate=False)
    out = []
    for f in FACTS:
        try:
            out.append(getattr(x, "is_" + f))
        except Exception as ex:  # noqa: BLE001
            out.append(type(ex).__name__)
    return out


# PRs #30523/#30667: these exact zero-base cases no longer infer finite or
# complex merely from the old, erroneous algebraic=True. All three fields
# were checked against an isolated reference with just those PRs applied;
# retain the other 17 live-reference facts and every original argument pair.
MASTER_ZERO_EXPONENTS = {"-2*I", "-I/2", "I/2", "1 + I", "-oo", "zoo", "nan"}


# Add of numbers needs minimal_polynomial for cancelling sums.
@pytest.mark.parametrize("op", ["Pow", "Mul"])
@pytest.mark.parametrize("b", VALS)
def test_facts_same_as_sympy(op, b):
    for e in VALS:
        actual, expected = facts(sympy_bela, op, b, e), facts(sympy, op, b, e)
        if op == "Pow" and b == "0" and e in MASTER_ZERO_EXPONENTS:
            for name in ["finite", "complex", "algebraic"]:
                expected[FACTS.index(name)] = (
                    False if name == "algebraic" and e == "-oo" else None
                )
        assert actual == expected, (op, b, e)
