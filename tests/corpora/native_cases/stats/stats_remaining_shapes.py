"""Existing domain/error/compound/marginal kernels through shared shapes."""

from _native_case_types import ST, E, T


def record(home, name, *args):
    return ST("stats." + home + "." + name, *args)


def expr(name, *args):
    return ST("expr." + name, *args)


CASES = []
x, y = E("x"), E("y")
dx = record("crv", "SingleContinuousDomain", x, E("Interval(0, 1)"))
dy = record("crv", "SingleContinuousDomain", y, E("Interval(1, 2)"))
for owner, domain in (
    ("SingleContinuousDomain", dx),
    ("ProductContinuousDomain", record("crv", "ProductContinuousDomain", dx, dy)),
    (
        "ConditionalContinuousDomain",
        record("crv", "ConditionalContinuousDomain", dx, E("x > 1/2")),
    ),
):
    for args, kwargs in (
        ([domain, E("x*y")], {}),
        ([domain, E("x*y"), []], {}),
        ([domain, E("x*y"), [x]], {}),
        ([domain, x], {"unused": True}),
    ):
        CASES.append((owner + ".compute_expectation", args, kwargs))

for value in (
    E("x+y"),
    E("x*y"),
    E("exp(2*x)"),
    E("x**2"),
    E("sin(x)"),
    ST("Normal", T("N"), 0, 2),
):
    for covar in (False, True):
        CASES.append(("variance_prop", [value, [x], covar], {}))
    CASES.append(("variance_prop", [value], {}))

n = ST("Normal", T("nn"), 0, 1)
m = ST("Normal", T("mm"), 1, 2)
nd = record("crv_types", "NormalDistribution", n, 1)
cd = record("compound_rv", "CompoundDistribution", nd)
cs = record("compound_rv", "CompoundPSpace", E("C"), cd)
cv = record("rv", "RandomSymbol", E("C"), cs)
for flag in (False, True):
    CASES.append(("CompoundDistribution.pdf", [cd, x, flag], {}))
    CASES.append(("CompoundPSpace.compute_expectation", [cs, cv, None, flag], {}))
# A real product space: its two ordinary single-continuous components.
psn = record(
    "crv",
    "SingleContinuousPSpace",
    E("nn"),
    record("crv_types", "NormalDistribution", 0, 1),
)
psm = record(
    "crv",
    "SingleContinuousPSpace",
    E("mm"),
    record("crv_types", "NormalDistribution", 1, 2),
)
ps = record("rv", "IndependentProductPSpace", psn, psm)
for variables in (None, [], [n]):
    CASES.append(
        (
            "IndependentProductPSpace.compute_expectation",
            [ps, expr("Add", n, m), variables],
            {},
        )
    )

md = record("joint_rv", "MarginalDistribution", expr("Add", n, m), [n])
CASES.append(("MarginalDistribution.compute_pdf", [md, expr("Add", n, m), [m]], {}))
CASES.append(("MarginalDistribution.compute_pdf", [md, 3, []], {}))
CASES.append(("MarginalDistribution.marginalise_out", [md, m, m], {}))
