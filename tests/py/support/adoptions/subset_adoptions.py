"""Reviewed #26872 outcomes; never alter native calls or reference-cache data."""

import json
from pathlib import Path

DATA = json.loads(
    (Path(__file__).parents[2] / "sets" / "symbolic_subset_master.json").read_text()
)


POSITIVE_DATA = json.loads(
    (Path(__file__).parents[2] / "sets" / "symbolic_subset_positive.json").read_text()
)


def subset_positive_expected(case, reference):
    """Only literal reviewed outcomes for an exact minimized input."""
    row = next((row for row in POSITIVE_DATA["cases"] if row["case"] == case), None)
    if row is None:
        return reference
    assert reference in row["reviewed_references"], (case, reference)
    return row["adopted"]


def salted_subset_expected(source, seed, reference):
    row = DATA["salted_expectations"].get(source, {}).get(str(seed))
    if row is None:
        return reference
    assert reference == row["reference"], (source, seed, reference)
    return row["master"]


def subset_secondary_expected(source, reference):
    row = next(
        (row for row in DATA["secondary_expectations"] if row["source"] == source),
        None,
    )
    if row is None:
        return reference
    assert reference == row["reference"], (source, reference)
    return row["master"]
