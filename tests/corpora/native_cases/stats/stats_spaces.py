"""Probability-space method arguments are owned domains and densities."""

from _native_case_types import ST, E


def record(home, name, *args):
    return ST("stats." + home + "." + name, *args)


def gt(rv, point):
    return ST("expr.Gt", rv, point)


def random(symbol, space):
    return record("rv", "RandomSymbol", E(symbol), space)


CASES = []
true = ST("expr.Eq", 1, 1)
false = ST("expr.Eq", 1, 2)
x, y = E("x"), E("y")
cd = record("crv", "SingleContinuousDomain", x, E("Interval(0, 1)"))
cs = record("crv", "ContinuousPSpace", cd, E("Lambda(x, 1)"))
cx = random("x", cs)
dd = record("drv", "SingleDiscreteDomain", y, E("Range(1, 3)"))
ds = record("drv", "DiscretePSpace", dd, E("Lambda(y, 1/2)"))
dy = random("y", ds)
fd = record("frv", "SingleFiniteDomain", x, ST("expr.FiniteSet", 1, 2))
fs = record(
    "frv",
    "FinitePSpace",
    fd,
    {
        ST("expr.FiniteSet", E("(x, 1)")): E("1/2"),
        ST("expr.FiniteSet", E("(x, 2)")): E("1/2"),
    },
)
fx = random("x", fs)
sf = record("frv", "SingleFinitePSpace", x, record("frv_types", "DieDistribution", 2))
sx = random("x", sf)
sf2 = record("frv", "SingleFinitePSpace", y, record("frv_types", "DieDistribution", 2))
pf = record("frv", "ProductFinitePSpace", sf, sf2)
cs_single = record(
    "crv", "SingleContinuousPSpace", x, record("crv_types", "UniformDistribution", 0, 1)
)
prod = record("rv", "IndependentProductPSpace", cs_single, sf2)
normal_space = record(
    "crv", "SingleContinuousPSpace", x, record("crv_types", "NormalDistribution", 2, 4)
)
# Plain-symbol fallback reconstructs a space and intentionally drops kwargs.
CASES.append(
    ("ContinuousPSpace.probability", [normal_space, E("x < 1")], {"evaluate": False})
)
for owner, space, condition in (
    ("ContinuousPSpace", cs, gt(cx, E("1/2"))),
    ("DiscretePSpace", ds, gt(dy, 1)),
    ("FinitePSpace", fs, gt(fx, 1)),
    ("SingleFinitePSpace", sf, gt(sx, 1)),
    ("ProductFinitePSpace", pf, gt(sx, 1)),
    ("IndependentProductPSpace", prod, gt(random("x", cs_single), E("1/2"))),
):
    CASES.append((owner + ".probability", [space, condition], {}))
    for flag in (True, False, true, false):
        CASES.append((owner + ".probability", [space, flag], {}))
    if owner in ("ContinuousPSpace", "IndependentProductPSpace"):
        CASES.append((owner + ".probability", [space, condition], {"unused": True}))
    if owner in ("ContinuousPSpace", "DiscretePSpace", "FinitePSpace"):
        CASES.append((owner + ".where", [space, condition], {}))
        # Literal False creates a malformed SymPy finite domain whose own
        # as_boolean fails; it cannot be normalized by the reference runner.
        for flag in (True, true, false):
            CASES.append((owner + ".where", [space, flag], {}))
    if owner in ("DiscretePSpace", "FinitePSpace", "SingleFinitePSpace"):
        CASES.append((owner + ".conditional_space", [space, condition], {}))
        for flag in (True, False, true, false):
            CASES.append((owner + ".conditional_space", [space, flag], {}))
