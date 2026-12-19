"""Numberfield class uses ordinary Basic-backed fields, not an AlgNum payload."""

from _native_case_types import OB, ST, E

KEY = "sympy.core.numbers.AlgebraicNumber"
A = OB(KEY, E("sqrt(2)"))
B = OB(KEY, E("sqrt(2)"), [3, 2])
CLASS = ST("_obj_class", A)
CASES = [
    ("AlgebraicNumber.__new__", [CLASS, E("sqrt(2)")], {}),
    ("AlgebraicNumber.coeffs", [A], {}),
    ("AlgebraicNumber.native_coeffs", [B], {}),
    ("AlgebraicNumber.as_poly", [B, E("x")], {}),
    ("AlgebraicNumber.as_expr", [B], {}),
    ("AlgebraicNumber.field_element", [A, [3, 2]], {}),
    ("AlgebraicNumber.primitive_element", [B], {}),
    ("AlgebraicNumber.minpoly_of_element", [A], {}),
    ("AlgebraicNumber.minpoly_of_element", [B], {}),
    ("AlgebraicNumber.to_primitive_element", [B], {}),
    ("AlgebraicNumber.to_algebraic_integer", [A], {}),
    ("AlgebraicNumber.to_root", [A], {}),
    ("AlgebraicNumber.to_root", [B], {}),
    ("AlgebraicNumber._eval_evalf", [A, 53], {}),
    (
        "AlgebraicNumber._eval_simplify",
        [OB(KEY, E("1"))],
        {"measure": E("Lambda(x, x)"), "ratio": 1},
    ),
]
