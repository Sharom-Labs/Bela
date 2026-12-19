"""Attribute matrix compositions of the already verified real-bounds bug.

The RREF observations retain duplicate pivot indices: this verifies the scoped
scalar correction, not field/RREF validity for interval-valued input matrices.
"""

import json
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from accumbounds_real_scalar_reference import reference_accumbounds_real_scalar
from module_namespace import public

CASES = json.loads(
    (Path(__file__).parents[1] / "data/bounds_scalar_compositions.json").read_text()
)["cases"]


def outcome(module, spec):
    ns = public(module)
    ns["x"] = module.Symbol("x")
    ns["b"] = eval(spec["source"], ns)
    try:
        matrix = eval(spec["matrix"], ns)
        if spec["kind"] == "det":
            return ["ok", module.srepr(matrix.det(method=spec["method"]))]
        result, pivots = matrix.rref()
        return ["ok", module.srepr(result), list(pivots)]
    except Exception as error:  # noqa: BLE001 - capture the complete observation
        return ["err", type(error).__name__]


@pytest.mark.parametrize("case", CASES)
def test_literal_matrix_observations_use_the_original_scoped_correction(case):
    sympy.core.cache.clear_cache()
    assert outcome(sympy, case["spec"]) == case["old"]
    sympy.core.cache.clear_cache()
    with reference_accumbounds_real_scalar() as hits:
        expected = outcome(sympy, case["spec"])
    assert [sympy.srepr(value) for value in hits] == case["hits"]
    assert expected == case["expected"]
    assert outcome(sympy_bela, case["spec"]) == case["expected"]
    sympy.core.cache.clear_cache()
    assert outcome(sympy, case["spec"]) == case["old"]


def test_determinant_composition_cannot_erase_a_complex_specialization():
    x = sympy.Symbol("x")
    bounds = sympy.AccumBounds(-sympy.oo, sympy.oo)
    matrix = sympy.Matrix([[x, 0], [0, bounds]])
    sympy.core.cache.clear_cache()
    assert matrix.det() == bounds
    with reference_accumbounds_real_scalar() as hits:
        corrected = matrix.det()
    assert hits
    assert corrected == sympy.Mul(x, bounds)
    # Choosing the admissible scalar value b=1 and x=I gives det=I, not a
    # real value. The raw full real interval cannot enclose that determinant.
    assert sympy.Matrix([[sympy.I, 0], [0, 1]]).det() == sympy.I
    assert sympy.I.is_extended_real is False
    sympy.core.cache.clear_cache()
