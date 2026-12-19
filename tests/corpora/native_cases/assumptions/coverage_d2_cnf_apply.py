"""CNF application/distribution: structural fixtures and Boolean projections."""

from _native_case_types import ST, C, E, T

CLASS = C("assumptions.cnf.CNF")


def obj(kind, *args):
    return ST("_obj_construct", T(f"sympy.assumptions.cnf.{kind}"), *args)


def lit(expr):
    return obj("Literal", E(expr))


def project(value):
    return ("CNF.CNF_to_cnf", [CLASS, value], {})


CASES = [
    ("distribute_AND_over_OR", [], {}),
    ("distribute_AND_over_OR", [E("x"), E("y")], {}),
    ("distribute_AND_over_OR", [], {"bad": 1}),
    ("distribute_AND_over_OR", [obj("AND")], {}),
    ("distribute_AND_over_OR", [obj("OR")], {}),
    ("distribute_AND_over_OR", [[]], {}),
    ("distribute_AND_over_OR", [{}], {}),
    ("CNF.rcall", [], {}),
    ("CNF.rcall", [None, E("x")], {}),
    ("CNF.rcall", [1, E("x")], {}),
    ("CNF.rcall", [[], E("x")], {}),
    ("CNF.rcall", [obj("CNF")], {}),
    ("CNF.rcall", [obj("CNF"), E("x")], {}),
]

PROJECTION_CASES = []
x, y, z = [lit(s) for s in ["x", "y", "z"]]
for expr in [
    x,
    obj("AND", x),
    obj("OR", x, y),
    obj("AND", x, obj("OR", y, z)),
    obj("OR", obj("AND", x, y), obj("AND", y, z)),
    obj("AND", lit("True"), lit("False")),
    obj("OR", x, obj("Literal", E("x"), True)),
]:
    PROJECTION_CASES.append(project(ST("distribute_AND_over_OR", expr)))

for predicate in [
    "Q.positive",
    "Q.zero",
    "Q.positive | Q.zero",
    "Q.positive & ~Q.zero",
]:
    cnf = ST("CNF.to_CNF", CLASS, E(predicate))
    PROJECTION_CASES.append(project(ST("CNF.rcall", cnf, E("x"))))
