"""Reviewed verified-bug data: logic. Pure-moved from the shared ledger."""

import json
from pathlib import Path

# Xor interval simplification must retain the shared closed endpoint.
XOR_ENDPOINT_CORRECTIONS = {
    ("simplify.xor-closed-endpoint", "minimal"): (
        (
            "ok",
            "Or(GreaterThan(Symbol('y'), Integer(0)), StrictLessThan(Symbol('y'), Integer(-1)))",
        ),
        (
            "ok",
            "Or(GreaterThan(Symbol('y'), Integer(0)), LessThan(Symbol('y'), Integer(-1)))",
        ),
    ),
    ("simplify.xor-closed-endpoint", "original"): (
        (
            "ok",
            "Xor(Symbol('x'), GreaterThan(Symbol('y'), Float('-9.9999999999999999999999999999999999999999999999999999999999997e-21', precision=203)), StrictLessThan(Symbol('y'), Float('-6.14158999999999999999999999999985', precision=103)), And(GreaterThan(Symbol('y'), Float('-9.9999999999999999999999999999999999999999999999999999999999997e-21', precision=203)), StrictLessThan(Symbol('y'), Float('-6.14158999999999999999999999999985', precision=103))))",
        ),
        (
            "ok",
            "Xor(Symbol('x'), GreaterThan(Symbol('y'), Float('-9.9999999999999999999999999999999999999999999999999999999999997e-21', precision=203)), LessThan(Symbol('y'), Float('-6.14158999999999999999999999999985', precision=103)), And(GreaterThan(Symbol('y'), Float('-9.9999999999999999999999999999999999999999999999999999999999997e-21', precision=203)), LessThan(Symbol('y'), Float('-6.14158999999999999999999999999985', precision=103))))",
        ),
    ),
}

# Additional approved main-branch corrections, moved without outcome changes.
_relational_nonfinite_backlog = json.loads(
    (
        Path(__file__).resolve().parent
        / "../../fuzz/core/data/relational_nonfinite_backlog.json"
    ).read_text()
)

_boolean_infinity = json.loads(
    (
        Path(__file__).parents[2] / "logic/data/boolean_infinity_simplify.json"
    ).read_text()
)

RELATIONAL_NONFINITE_MASTER_CORRECTIONS = {
    ("relational.nonfinite-master", row["id"]): (
        tuple(row["sympy"]),
        tuple(row["adopted"]),
    )
    for row in _relational_nonfinite_backlog["cases"]
}

_nonfinite_composed = json.loads(
    (
        Path(__file__).resolve().parent
        / "../../fuzz/core/data/relational_nonfinite_composed.json"
    ).read_text()
)
CORRECTIONS = {
    ("relational.nonfinite-composed", name): (tuple(row["old"]), tuple(row["expected"]))
    for name, row in _nonfinite_composed["cases"].items()
}

BOOLEAN_INFINITY_CORRECTIONS = {
    ("simplify.boolean-infinity", row["id"]): (
        tuple(row["sympy"]),
        tuple(row["reviewed"]),
    )
    for row in _boolean_infinity["cases"]
}
