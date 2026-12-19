"""Literal master crash-fix wants; leave original calls and 1.14 outcomes intact."""

import ast
import json
from pathlib import Path

ROWS = json.loads(
    (
        Path(__file__).parents[1]
        / "core/relational/data/relational_parameter_safety_adoptions.json"
    ).read_text()
)["rows"]


def relational_parameter_expected(key, reference):
    row = next((row for row in ROWS if row["key"] == list(key)), None)
    if row is None:
        return reference
    assert reference == ast.literal_eval(row["reference"]), (key, reference)
    assert row["native"] == row["pin"]
    return ast.literal_eval(row["pin"])
