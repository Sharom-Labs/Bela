"""Binding and missing-field cases for five small physics state operations."""

from _native_case_types import T

CASES = [
    (op, args, kwargs)
    for op in (
        "Body.clear_loads",
        "ForceActuator.to_loads",
        "Arch.shear_force_at",
        "Arch.bending_moment_at",
        "Arch.axial_force_at",
    )
    for args, kwargs in (
        ([], {}),
        ([None], {}),
        ([42], {}),
        ([True], {}),
        ([T("N")], {}),
        ([[]], {}),
        ([{}], {}),
        ([None], {"unexpected": 1}),
    )
]
CASES += [
    ("Arch.change_support_type", args, kwargs)
    for args, kwargs in (
        ([], {}),
        ([None], {}),
        ([None, None, None], {}),
        ([None, T("bad")], {}),
        ([None, T("roller")], {}),
        ([None, None, T("bad")], {}),
        ([None, None, None, 1], {}),
        ([None], {"unexpected": 1}),
    )
]
