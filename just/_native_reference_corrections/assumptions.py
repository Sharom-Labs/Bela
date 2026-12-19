"""Reviewed native reference corrections: assumptions. Pure-moved from the shared ledger."""

import json
from pathlib import Path

CORRECTIONS = {}

# Existing #27492 adoption: retain the explicit composite equivalences in
# public known-fact formulas, just as before their shared-table migration.
# Both complete observations were derived independently with SymPy; this
# loads literal data, never computes an expectation from the native result.
for _formula in json.loads(
    (
        Path(__file__).resolve().parents[2]
        / "tests/py/assumptions/data/known_fact_formulas_27492.json"
    ).read_text(encoding="utf-8")
):
    if _formula["sympy_1_14"] != _formula["atomic_equivalences"]:
        CORRECTIONS[
            (_formula["op"], repr(_formula["args"]), repr(_formula["kwargs"]))
        ] = (
            _formula["sympy_1_14"],
            _formula["atomic_equivalences"],
            "docs/notes/assumptions-27492.md#cnf-algorithm-not-an-expressioncount-shortcut",
        )
