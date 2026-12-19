"""Assumptions binding cases; full unordered tables use the standalone C workflow."""

from _native_case_types import E

CASES = [
    ("get_all_known_facts", [E("1")], {}),
    ("get_all_known_matrix_facts", [E("1")], {}),
    ("get_all_known_number_facts", [E("1")], {}),
    ("get_composite_predicates", [E("1")], {}),
    ("get_relevant_clsfacts", [], {}),
    (
        "generate_known_facts_dict",
        [[E("Q.even(x)"), E("Q.odd(x)")], E("~(Q.even(x) & Q.odd(x))")],
        {},
    ),
    ("single_fact_lookup", [[E("x"), E("y")], E("Implies(x, y)")], {}),
    ("lra_satask", [E("Q.gt(x, 0)"), E("Q.gt(x, 1)")], {}),
    ("lra_satask", [E("Q.gt(x, 0)")], {"context": [E("Q.gt(x, 1)")]}),
    ("lra_satask", [E("Q.even(x)")], {}),
]

for name, predicate, args in [
    ("Predicate.eval", "integer", (2,)),
    ("BinaryRelation.eval", "eq", (2, 2)),
    ("EqualityPredicate.eval", "eq", (2, 3)),
    ("GreaterThanPredicate.eval", "ge", (3, 2)),
    ("LessThanPredicate.eval", "le", (3, 2)),
    ("StrictGreaterThanPredicate.eval", "gt", (3, 2)),
    ("StrictLessThanPredicate.eval", "lt", (2, 3)),
    ("UnequalityPredicate.eval", "ne", (2, 3)),
]:
    CASES.append((name, [E(f"Q.{predicate}"), tuple(E(str(arg)) for arg in args)], {}))
    if name != "BinaryRelation.eval":
        # Q.eq overrides eval: a missing-argument call would test the derived
        # Python descriptor rather than this explicitly selected base operation.
        CASES.append((name, [E(f"Q.{predicate}")], {}))
