"""Known-fact formulas (get_known_facts, get_number_facts, get_matrix_facts)
against the pinned 27492 observation.

Pin the entire unmodified 1.14 observation AND the independently constructed
formula with its twelve explicit equivalences; do not normalize either result.
"""

import importlib
import json
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

OBSERVATIONS = json.loads(
    (Path(__file__).parent / "data/known_fact_formulas_27492.json").read_text()
)


def observation(name, args):
    return next(
        row
        for row in OBSERVATIONS
        if row["op"] == name and row["args"] == args and not row["kwargs"]
    )


def test_pinned_formulas_rederive_independently_from_sympy():
    facts = importlib.import_module("sympy.assumptions.facts")
    for pinned in OBSERVATIONS:
        arg = pinned["args"][0] if pinned["args"] else pinned["kwargs"].get("x")
        x = sympy.Symbol("x") if arg is None else sympy.sympify(arg)
        original = getattr(facts, pinned["op"])(x)
        assert str(original) == pinned["sympy_1_14"]
        if pinned["op"] != "get_matrix_facts":
            original = sympy.And(
                original,
                *(
                    sympy.Equivalent(p(x), formula.rcall(x))
                    for p, formula in facts.get_composite_predicates().items()
                ),
            )
        assert str(original) == pinned["atomic_equivalences"]


@pytest.mark.parametrize(
    "name", ["get_known_facts", "get_number_facts", "get_matrix_facts"]
)
@pytest.mark.parametrize("placeholder", [None, "z", 2])
def test_fact_formula_and_c_adapter(name, placeholder):
    reference = getattr(importlib.import_module("sympy.assumptions.facts"), name)
    native = getattr(importlib.import_module("sympy_bela.sympy.assumptions.facts"), name)
    expected_arg = (
        sympy.Symbol(placeholder) if isinstance(placeholder, str) else placeholder
    )
    actual_arg = (
        sympy_bela.Symbol(placeholder) if isinstance(placeholder, str) else placeholder
    )
    pinned = observation(name, [placeholder])
    assert str(reference(expected_arg)) == pinned["sympy_1_14"]
    expected = pinned["atomic_equivalences"]
    result = native(actual_arg)
    assert str(result) == expected


@pytest.mark.parametrize(
    "name", ["get_known_facts", "get_number_facts", "get_matrix_facts"]
)
def test_default_placeholder(name):
    native = getattr(importlib.import_module("sympy_bela.sympy.assumptions.facts"), name)
    reference = getattr(importlib.import_module("sympy.assumptions.facts"), name)
    result = native()
    pinned = observation(name, [])
    assert str(reference()) == pinned["sympy_1_14"]
    assert str(result) == pinned["atomic_equivalences"]
