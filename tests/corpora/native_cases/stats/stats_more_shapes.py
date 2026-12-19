"""Domain/statistic/matrix-density shapes use real expression constructors."""

from _native_case_types import MM, ST, E, M, T


def expr(name, *args):
    return ST("expr." + name, *args)


def stats(home, name, *args):
    return ST("stats." + home + "." + name, *args)


CASES = []
x, y = E("x"), E("y")
cd = stats("crv", "SingleContinuousDomain", x, E("Interval(0, 1)"))
cy = stats("crv", "SingleContinuousDomain", y, E("Interval(1, 2)"))
fd = stats("frv", "SingleFiniteDomain", x, expr("FiniteSet", 1, 2))
domains = [
    ("SingleContinuousDomain", cd),
    ("ProductContinuousDomain", stats("crv", "ProductContinuousDomain", cd, cy)),
    (
        "ConditionalContinuousDomain",
        stats("crv", "ConditionalContinuousDomain", cd, E("x > 1/2")),
    ),
    (
        "SingleDiscreteDomain",
        stats("drv", "SingleDiscreteDomain", x, expr("FiniteSet", 1, 2)),
    ),
    (
        "FiniteDomain",
        stats(
            "frv",
            "FiniteDomain",
            expr(
                "FiniteSet",
                expr("FiniteSet", E("(x, 1)")),
                expr("FiniteSet", E("(x, 2)")),
            ),
        ),
    ),
    (
        "ConditionalFiniteDomain",
        stats("frv", "ConditionalFiniteDomain", fd, E("x > 1")),
    ),
    ("ConditionalDomain", stats("rv", "ConditionalDomain", cd, E("x > 1/2"))),
    ("ProductDomain", stats("rv", "ProductDomain", cd, cy)),
]
for owner, domain in domains:
    CASES.append((owner + ".as_boolean", [domain], {}))

n = ST("Normal", T("N"), 2, 3)
m = ST("Normal", T("M"), 0, 1)
for owner, arguments in (
    ("Expectation", [expr("Add", n, m, 2)]),
    ("Variance", [expr("Add", expr("Mul", 2, n), m, 3)]),
    ("Covariance", [expr("Add", n, m), expr("Mul", 2, n)]),
):
    value = stats("symbolic_probability", owner, *arguments)
    CASES.append((owner + ".expand", [value], {}))
    CASES.append((owner + ".expand", [value], {"deep": False}))
    CASES.append((owner + ".evaluate_integral", [value], {}))
p = stats("symbolic_probability", "Probability", expr("Eq", n, 0))
CASES.append(("Probability.evaluate_integral", [p], {}))

for owner in ("ExpectationMatrix", "VarianceMatrix", "CrossCovarianceMatrix"):
    vector = expr("ImmutableMatrix", [[n], [m]])
    args = [vector, vector] if owner == "CrossCovarianceMatrix" else [vector]
    value = stats("symbolic_multivariate_probability", owner, *args)
    CASES.append((owner + ".expand", [value], {}))
    constant = M("((1,),(2,))")
    args = [constant, constant] if owner == "CrossCovarianceMatrix" else [constant]
    CASES.append(
        (
            owner + ".expand",
            [stats("symbolic_multivariate_probability", owner, *args)],
            {},
        )
    )

scale = M("((1,0),(0,1))")
normal_location = M("((0,),(0,))")
specs = [
    ("MatrixGammaDistribution", [2, 1, scale], M("((2,0),(0,2))")),
    ("WishartDistribution", [3, scale], M("((2,0),(0,2))")),
    (
        "MatrixNormalDistribution",
        [normal_location, scale, M("((1,),)")],
        M("((1,),(2,))"),
    ),
    (
        "MatrixStudentTDistribution",
        [3, normal_location, M("((1,),)"), scale],
        M("((1,),(2,))"),
    ),
]
for owner, parameters, value in specs:
    dist = stats("matrix_distributions", owner, *parameters)
    for v in (value, MM(value), [[1, 0], [0, 1]], 2, E("x")):
        CASES.append((owner + ".pdf", [dist, v], {}))
    symbol = expr("MatrixSymbol", T("Y"), 2, 2)
    CASES.append((owner + ".pdf", [dist, symbol], {}))

for mu, b in (
    (0, 1),
    (E("mu"), E("b")),
    (0, -1),
    ([0, 0], [[1, 0], [0, 1]]),
    (normal_location, scale),
    (MM(normal_location), MM(scale)),
    ([0, 0], 1),
    (0, scale),
):
    CASES.append(("Laplace", [T("L"), mu, b], {}))
