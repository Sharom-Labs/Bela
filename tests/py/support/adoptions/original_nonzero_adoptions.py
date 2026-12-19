"""Reviewed false-root corrections; old reference data stays intact."""

import ast
import json
from pathlib import Path

DATA = json.loads(
    (
        Path(__file__).parents[2]
        / "solvers"
        / "data"
        / "original_nonzero_expectations.json"
    ).read_text()
)


def original_nonzero_expected(key, reference):
    rows = DATA["nonzero_cases"]
    row = next((row for row in rows if row["key"] == list(key)), None)
    if row is None:
        return reference
    assert reference == ast.literal_eval(row["reference"]), (key, reference)
    return ast.literal_eval(row["native"])
