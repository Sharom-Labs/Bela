"""Explicit finite-rational fixes; real 1.14 reference data stays untouched."""

import ast
import json
from pathlib import Path

DATA = json.loads(
    (
        Path(__file__).parents[1]
        / "integrals"
        / "rationaltools"
        / "data"
        / "regular_rational_expectations.json"
    ).read_text()
)


def regular_rational_expected(key, reference):
    row = next((row for row in DATA["cases"] if row["key"] == list(key)), None)
    if row is None:
        return reference
    assert reference == ast.literal_eval(row["reference"]), (key, reference)
    # Exact coefficient/full-primitive certificates are in
    # test_regular_rational_master.py, not inferred from this answer table.
    return ast.literal_eval(row["native"])
