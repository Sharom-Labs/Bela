"""Raw reviewed master outcomes for the shared comparable integer protocol."""

import ast
import json
from pathlib import Path

DATA = json.loads(
    (
        Path(__file__).resolve().parents[1]
        / "core/numbers/data/integer_kernel_adoptions.json"
    ).read_text()
)
ROWS = {tuple(row["key"]): row for row in DATA["rows"]}


def integer_kernel_expected(key, reference):
    row = ROWS.get(tuple(key))
    if row is None:
        return reference
    assert repr(reference) == row["reference"], (key, "1.14 outcome drift", reference)
    assert row["certificate"]
    return ast.literal_eval(row["native"])
