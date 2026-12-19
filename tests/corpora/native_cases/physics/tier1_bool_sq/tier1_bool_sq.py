"""ANF conversion and native Dummy construction (no constructor-string parsing).

The standalone native_tier1_bool_sq client additionally builds products/sums
with above/below/general dummies and verifies canonical term combination.
"""

from _native_case_types import ST, E, T

CASES = []
for expr in [
    "And(x,y)",
    "Or(x,y)",
    "Not(And(x,y))",
    "Implies(x,y)",
    "Equivalent(x,y)",
    "Xor(x,And(y,z))",
    "Or(x,And(y,Not(z)))",
]:
    for deep in (True, False):
        CASES.append(("BooleanFunction.to_anf", [E(expr)], {"deep": deep}))
for expr in [E("x+y"), ST("Symbol.as_dummy", E("i"))]:
    for new in (False, True):
        CASES.append(("substitute_dummies", [expr], {"new_indices": new}))
        CASES.append(
            (
                "substitute_dummies",
                [expr],
                {
                    "new_indices": new,
                    "pretty_indices": {
                        T("above"): T("ab"),
                        T("below"): T("ij"),
                        T("general"): T("pq"),
                    },
                },
            )
        )
