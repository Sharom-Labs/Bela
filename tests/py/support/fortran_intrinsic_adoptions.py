"""Exact old AST expectations for the corrected Fortran intrinsic helpers."""

import json
from pathlib import Path

DATA = json.loads(
    (
        Path(__file__).parents[1] / "codegen/data/fortran_intrinsic_expectations.json"
    ).read_text()
)


def fortran_intrinsic_expected(key, reference):
    for case in DATA["cases"]:
        if list(key) == case["key"]:
            assert reference == case["reference"], (key, reference)
            return case["corrected"]
    return reference
