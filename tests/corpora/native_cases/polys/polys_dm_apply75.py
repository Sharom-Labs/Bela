"""DomainMatrix mapping/printing with live ordinary fields."""

from _native_case_types import DMX, OB, D, E

CASES = []
for domain in ("ZZ", "QQ"):
    for expression in ("x", "x**2", "x+1"):
        CASES.append(
            (
                "DomainMatrix.applyfunc",
                [DMX([[1, 2], [3, 0]], domain), E(f"Lambda(x,{expression})")],
                {},
            )
        )
CASES.append(
    ("DomainMatrix.applyfunc", [DMX([[1, 2]], "ZZ"), E("Lambda(x,x/2)"), D("QQ")], {})
)
for rows in ([[1, 2]], [[1, 0], [0, 1]], []):
    CASES.append(("DomainMatrix.__repr__", [DMX(rows, "ZZ")], {}))
# Direct calls accept any owner satisfying the source protocol.
IDEAL = "sympy.polys.agca.ideals.Ideal"
rep = OB(IDEAL, D("ZZ"), applyfunc=E("Lambda((x,y),x)"))
owner = OB(IDEAL, D("ZZ"), rep=rep, domain=E("y"), from_rep=E("Lambda(x,x)"))
CASES.append(("DomainMatrix.applyfunc", [owner, E("x")], {}))
