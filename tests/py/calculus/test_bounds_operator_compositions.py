"""Attribute dispatch changes to the independently reviewed real-scalar rule.

These observations do not certify analytic Taylor series of sin(infinity), or
field-valid Cardano roots for interval-valued matrices. They isolate the scalar
operator defect and retain the entire old and corrected Source observations.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from accumbounds_real_scalar_reference import reference_accumbounds_real_scalar
from bounds_operator_compositions import (
    canonical_metadata,
    expected_composition,
    literal_outcome,
    observed,
)

CASES = json.loads(
    (Path(__file__).parent / "data/bounds_gate33_compositions.json").read_text()
)["cases"]


def hit_record(value):
    return {
        "expression": canonical_metadata(sympy.srepr(value)),
        "extended_real": value.is_extended_real,
    }


@pytest.mark.parametrize("case", CASES)
def test_complete_literal_composition_is_derived_from_original_source_guard(case):
    spec = case["spec"]
    sympy.core.cache.clear_cache()
    old = observed(sympy, spec)
    assert canonical_metadata(old) == literal_outcome(spec, case["old"])
    sympy.core.cache.clear_cache()
    with reference_accumbounds_real_scalar() as hits:
        expected = observed(sympy, spec)
    assert hits
    assert [hit_record(value) for value in hits] == case["hits"]
    assert all(value.is_extended_real is not True for value in hits)
    assert canonical_metadata(expected) == literal_outcome(spec, case["expected"])
    assert expected_composition(spec, old) == expected
    answer = expected
    if "NonElementaryIntegral(" in expected and "even=True" in str(spec):
        # bela proves nothing with a symbol that is declared an integer.
        answer = expected.replace("NonElementaryIntegral(", "Integral(")
    assert observed(sympy_bela, spec) == answer
    sympy.core.cache.clear_cache()
    assert observed(sympy, spec) == old


def test_dummy_metadata_check_preserves_alias_topology_and_math():
    assert canonical_metadata(
        "Tuple(Dummy('t', dummy_index=7), Dummy('t', dummy_index=7))"
    ) == canonical_metadata(
        "Tuple(Dummy('t', dummy_index=-42), Dummy('t', dummy_index=-42))"
    )
    assert canonical_metadata(
        "Tuple(Dummy('t', dummy_index=7), Dummy('t', dummy_index=7))"
    ) != canonical_metadata(
        "Tuple(Dummy('t', dummy_index=7), Dummy('t', dummy_index=8))"
    )
    assert canonical_metadata("Integer(1)") != canonical_metadata("Integer(2)")
