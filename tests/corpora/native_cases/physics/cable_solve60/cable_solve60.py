"""Shared-API cases: cable_solve60 (scaffolded by just/native/new_op.py;
review, and add cases for real results and errors)."""

from _native_case_types import E, M, T  # noqa: F401

CASES = []

CASES.extend(
    [
        ("Cable.solve", [E("c")], {}),
        ("Cable.solve", [E("c"), E("58.58")], {}),
    ]
)
