"""Exact old outcomes plus independently certified coefficient/domain corrections."""

import ast
import json
from pathlib import Path

DATA = json.loads(
    (
        Path(__file__).resolve().parents[2]
        / "solvers/data/nonfinite_solver_capabilities.json"
    ).read_text()
)
ROWS = {tuple(row["key"]): row for row in DATA["rows"]}


def nonfinite_solver_expected(key, reference):
    row = ROWS.get(tuple(key))
    if row is None:
        return reference
    assert repr(reference) == row["reference"], (key, "1.14 outcome drift", reference)
    assert row["certificate"]
    return ast.literal_eval(row["native"])
