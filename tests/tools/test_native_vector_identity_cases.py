"""Vector verifier cases call the declared base, not a receiver override."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import pytest


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize(
    "op, expected",
    [
        ("BasisDependent.as_numer_denom", "(None, 1)"),
        ("BasisDependent.as_coeff_Mul", "(1, None)"),
        ("BasisDependentZero.normalize", "None"),
    ],
)
def test_unbound_vector_identity_case(library, op, expected):
    import sys

    root = Path(__file__).resolve().parents[2]
    sys.path.insert(0, str(root / "just"))
    import just.capi.gen_capi_native_tests as generator

    assert generator.call(__import__(library), op, [None], {}) == expected
