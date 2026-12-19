"""Cartan constructor and exceptional-root cases through general objects."""

from _native_case_types import ST, T


def cartan(letter, rank):
    key = T(f"sympy.liealgebras.type_{letter.lower()}.Type{letter}")
    return ST("_obj_construct", key, rank)


standard = ST(
    "_obj_construct", T("sympy.liealgebras.cartan_type.Standard_Cartan"), "A", 3
)
standard_class = ST("_obj_class", standard)
CASES = [
    ("Standard_Cartan.__new__", [standard_class, "A", 3], {}),
    ("Standard_Cartan.__new__", [standard_class, "caller", [1, 2]], {}),
]
for letter, rank in [
    ("A", 3),
    ("B", 3),
    ("C", 3),
    ("D", 4),
    ("E", 6),
    ("F", 4),
    ("G", 2),
]:
    owner = ST("_obj_class", cartan(letter, rank))
    CASES.append((f"Type{letter}.__new__", [owner, rank], {}))
    CASES.append((f"Type{letter}.__new__", [owner, 0], {}))
for letter, rank in [("E", 6), ("E", 7), ("E", 8), ("F", 4)]:
    CASES.append((f"Type{letter}.positive_roots", [cartan(letter, rank)], {}))
