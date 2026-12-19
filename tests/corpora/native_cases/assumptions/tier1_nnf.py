"""NNF conversion and its portable low-level object protocol."""

from _native_case_types import ST, E, T

CASES = [
    ("to_NNF", [E("Implies(x, y)")], {}),
    ("to_NNF", [E("Eq(x, y)")], {}),
    ("to_NNF", [E("~(x & y)")], {}),
    (
        "to_NNF",
        [E("Q.nonpositive(x)")],
        {"composite_map": {E("Q.nonpositive"): E("Q.negative | Q.zero")}},
    ),
    ("to_NNF", [], {}),
]

for kind in ("AND", "OR"):
    literals = [
        ST("_obj_construct", T("sympy.assumptions.cnf.Literal"), E(pred))
        for pred in ("Q.negative", "Q.zero")
    ]
    obj = ST("_obj_construct", T(f"sympy.assumptions.cnf.{kind}"), *literals)
    for method in ("__str__", "__repr__", "__invert__"):
        CASES.append((f"{kind}.{method}", [obj], {}))
    # Predicate objects have library-specific hashes. Nonempty hash
    # consistency across our adapters is checked in the focused Python tests.
    empty = ST("_obj_construct", T(f"sympy.assumptions.cnf.{kind}"))
    CASES.append((f"{kind}.__hash__", [empty], {}))
    CASES.append((f"{kind}.__eq__", [obj, obj], {}))
    wrapped = ST("_obj_construct", T("sympy.assumptions.cnf.Literal"), obj)
    CASES.append((f"{kind}.__eq__", [wrapped, obj], {}))
    negated = ST("_obj_construct", T("sympy.assumptions.cnf.Literal"), obj, True)
    other = "OR" if kind == "AND" else "AND"
    CASES.append((f"{other}.__str__", [negated], {}))
    CASES.append((f"{kind}.rcall", [obj, E("x")], {}))
    CASES.append((f"{kind}.__init__", [obj, *literals], {}))
