"""Live Bessel table lookups and sequential substitution on both adapters."""

from _native_case_types import FH, OB, E

TABLE = "sympy.integrals.heurisch.BesselTable"
FUNCS = ["besselj", "bessely", "hankel1", "hankel2", "besseli", "besselk", "jn", "yn"]
APPLICATIONS = [f"{f}(n,z)" for f in FUNCS] + ["sin(n)"]
CASES = [("BesselTable.has", [OB(TABLE), FH(f)], {}) for f in APPLICATIONS]
CASES += [
    ("BesselTable.diffs", [OB(TABLE), FH(f), E(n), E(z)], {})
    for f in APPLICATIONS
    for n, z in [("3", "x"), ("a", "b")]
]
CASES += [
    (
        "BesselTable.diffs",
        [
            OB("sympy.assumptions.cnf.CNF", table={"key": pair}, n=E("n"), z=E("z")),
            "key",
            E("z"),
            E("x"),
        ],
        {},
    )
    for pair in [(E("n+z"), E("n*z")), (), (E("n"),), (E("n"), E("z"), E("x"))]
]
CASES += [
    ("BesselTable.has", [OB(TABLE), []], {}),
    ("BesselTable.has", [None, "x"], {}),
]
