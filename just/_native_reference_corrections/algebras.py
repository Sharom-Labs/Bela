"""Reviewed native reference corrections: algebras. Pure-moved from the shared ledger."""

import json
from pathlib import Path

from _native_case_types import ST, E, T

CORRECTIONS = {}

# Existing #30141 adoption, projected from its already-reviewed literal ledger.
# Pin the live 1.14 string as well; never obtain an expectation from bela.
_quaternion_exp_ledger = json.loads(
    (
        Path(__file__).resolve().parents[2]
        / "tests/py/algebras/quaternion_exp_master.json"
    ).read_text(encoding="utf-8")
)

for _parts, _expression in [
    ((1, 2, 3, 4), "q1.exp()"),
    ((0, 1, 0, 0), "Quaternion(0, 1, 0, 0).exp()"),
    ((E("w"), E("x"), E("y"), E("z")), "q.exp()"),
]:
    _entry = _quaternion_exp_ledger[_expression]
    _fixture = ST("_obj_construct", T("sympy.algebras.quaternion.Quaternion"), *_parts)
    CORRECTIONS[("Quaternion.exp", repr([_fixture]), "{}")] = (
        _entry["sympy114"].split(" | ", 1)[1],
        _entry["expected"].split(" | ", 1)[1],
        "docs/known-differences.md#adopted-master-corrections-quaternion-singularities",
    )

CORRECTIONS[
    (
        "Quaternion.exp",
        repr(
            [
                ST(
                    "_obj_construct",
                    T("sympy.algebras.quaternion.Quaternion"),
                    0,
                    0,
                    0,
                    0,
                )
            ]
        ),
        "{}",
    )
] = (
    "1 + nan*i + nan*j + nan*k",
    "1 + 0*i + 0*j + 0*k",
    "docs/known-differences.md#adopted-master-corrections-quaternion-singularities",
)

# Existing #28565 subset: positive real scalar and provably zero norm only.
for _parts, _old, _target in [
    ((1, 0, 0, 0), "0 + nan*i + nan*j + nan*k", "0 + 0*i + 0*j + 0*k"),
    (
        (0, 0, 0, 0),
        "zoo + nan*i + nan*j + nan*k",
        ("ValueError", "Cannot compute logarithm for a zero quaternion"),
    ),
]:
    _fixture = ST("_obj_construct", T("sympy.algebras.quaternion.Quaternion"), *_parts)
    CORRECTIONS[("Quaternion.log", repr([_fixture]), "{}")] = (
        _old,
        _target,
        "docs/known-differences.md#adopted-master-corrections-quaternion-singularities",
    )
