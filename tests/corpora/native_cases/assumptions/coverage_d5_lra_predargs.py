"""Predicate/argument sets from mutable encoding state, plus exact errors."""

from _native_case_types import OB, E, T

OP = "get_all_pred_and_expr_from_enc_cnf"
CASES = [
    (OP, [], {}),
    (OP, [None], {}),
    (OP, [1], {}),
    (OP, [[]], {}),
    (OP, [{}], {}),
    (OP, [None, None], {}),
    (OP, [], {"bad": 1}),
]
for names in [
    [],
    ["x"],
    ["Q.positive(x)"],
    ["Q.eq(x, y)"],
    ["Q.positive(x)", "Q.positive(y)", "Q.zero(x)"],
    ["Q.positive(Abs(x*y))", "Q.eq(x, y)", "x", "True", "False"],
    ["Q.integer(x + y)", "Q.gt(y, z)", "Q.real", "Eq(x, y)"],
]:
    encoding = {E(name): i + 1 for i, name in enumerate(names)}
    CASES.append((OP, [OB("sympy.assumptions.cnf.EncodedCNF", [], encoding)], {}))
for value in [None, 1, [], [1, 2], E("x"), T("x")]:
    CASES.append((OP, [OB("sympy.assumptions.cnf.EncodedCNF", encoding=value)], {}))
CASES.append((OP, [], {"enc_cnf": OB("sympy.assumptions.cnf.EncodedCNF")}))
