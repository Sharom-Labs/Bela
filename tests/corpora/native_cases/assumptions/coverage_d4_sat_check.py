"""SAT classification: real mutable CNFs, truth table and binding errors."""

from _native_case_types import OB, ST, C, E

CLASS = C("assumptions.cnf.CNF")


def cnf(expression):
    return ST("CNF.to_CNF", CLASS, E(expression))


def encoded(expression):
    return OB("sympy.assumptions.cnf.EncodedCNF", expression)


CASES = [
    ("check_satisfiability", [], {}),
    ("check_satisfiability", [None], {}),
    ("check_satisfiability", [None, None], {}),
    ("check_satisfiability", [None, None, None], {}),
    ("check_satisfiability", [None, None, None, None], {}),
    ("check_satisfiability", [], {"bad": 1}),
    ("check_satisfiability", [None, None, 1], {}),
    ("check_satisfiability", [None, None, []], {}),
    ("check_satisfiability", [None, None, {}], {}),
]
for prop, neg in [("x", "~x"), ("x & y", "~x | ~y"), ("True", "False")]:
    for data in [[], [{1}], [{-1}], [{1}, {-1}], [set()]]:
        facts = OB("sympy.assumptions.cnf.EncodedCNF", data, {E("x"): 1})
        CASES.append(("check_satisfiability", [cnf(prop), cnf(neg), facts], {}))
# Each input is independent; the helper is not allowed to infer _prop itself.
for left, right in [("x", "x"), ("False", "False"), ("True", "True")]:
    CASES.append(("check_satisfiability", [cnf(left), cnf(right), encoded([])], {}))
CASES.append(
    (
        "check_satisfiability",
        [],
        {"prop": cnf("x"), "_prop": cnf("~x"), "factbase": encoded([])},
    )
)
