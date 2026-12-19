"""Convenience wrappers use the existing shared constructors and helpers."""

from _native_case_types import D, P

CASES = []
for polynomial in ("x**2 - 2", "x**2 + 1", "x**3 - 2"):
    CASES.append(("Domain.alg_field_from_poly", [D("QQ"), P(polynomial)], {}))
    CASES.append(("Domain.alg_field_from_poly", [D("QQ"), P(polynomial), "alpha"], {}))
for n in (3, 4, 5):
    CASES.append(("Domain.cyclotomic_field", [D("QQ"), n], {}))
    CASES.append(("Domain.cyclotomic_field", [D("QQ"), n, True], {}))

CASES += [
    ("Domain.alg_field_from_poly", [D("QQ"), P("x**2 - 2")], {"root_index": 0}),
    ("Domain.alg_field_from_poly", [D("QQ"), P("x**2 - 2")], {"root_index": 2}),
    ("Domain.cyclotomic_field", [D("QQ"), 1], {}),
    ("Domain.cyclotomic_field", [D("QQ"), 0], {}),
    ("Domain.cyclotomic_field", [D("QQ"), 3], {"alias": "omega", "root_index": 0}),
]
