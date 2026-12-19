"""Codegen scalar short-circuit evaluation and argument derivatives."""

from _native_case_types import ST, C, E

CASES = []
for name in ["log1p", "log2", "log10", "isnan", "isinf"]:
    for arg in ["0", "1", "8", "Rational(1,2)", "x", "2**x", "10**x", "oo", "nan"]:
        CASES.append((name + ".eval", [C("codegen.cfunctions." + name), E(arg)], {}))
for name, args in [("exp2", [E("x")]), ("fma", [E("x"), E("y"), E("z")])]:
    for index in [1, 2, 3, 0, True, 1.0, 2.0, 3.0]:
        CASES.append(
            (name + ".fdiff", [ST("codegen.cfunctions." + name, *args), index], {})
        )
