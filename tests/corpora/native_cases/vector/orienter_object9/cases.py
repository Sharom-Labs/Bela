"""Ordinary Orienter construction and instance-field reads."""

from _native_case_types import OB

KEY = "sympy.vector.orienters.Orienter"
CASES = [
    ("Orienter.rotation_matrix", [OB(KEY)], {}),
    ("Orienter.rotation_matrix", [OB(KEY, _parent_orient=42)], {}),
    ("Orienter.rotation_matrix", [OB(KEY, None, _parent_orient=[1, 2])], {}),
    ("Orienter.rotation_matrix", [OB(KEY, _parent_orient=None)], {}),
]
