"""Shared stats query and distribution/space method cases."""

from _native_case_types import ST, E, R, T

U = ST("Uniform", T("U"), 0, 1)
G = ST("Geometric", T("G"), E("Rational(1, 2)"))
D = ST("Die", T("D"), 3)
N = ST("Normal", T("N"), 0, 1)

CASES = [
    ("pspace", [U], {}),
    ("pspace", [D], {}),
    ("pspace", [3], {}),
    ("pspace", [ST("ContinuousRV", E("x"), E("exp(-x**2)/sqrt(pi)"))], {}),
    ("pspace", [ST("DiscreteRV", E("x"), E("1/2"), E("FiniteSet(1, 2)"))], {}),
    ("is_random", [U], {}),
    ("is_random", [E("x")], {}),
    ("is_random", [3], {}),
    ("random_symbols", [N], {}),
    ("random_symbols", [E("x")], {}),
    ("random_symbols", [3], {}),
    ("cdf", [U], {}),
    ("cdf", [D], {}),
    ("cdf", [G], {}),
    ("characteristic_function", [N], {}),
    ("moment_generating_function", [N], {}),
    ("quantile", [U], {}),
    ("given", [U], {}),
    ("given", [E("x")], {}),
    ("where", [R("Die('D',3)>1")], {}),
    ("where", [E("x>0")], {}),
    ("dependent", [U, N], {}),
    ("dependent", [U, U], {}),
    ("independent", [U, N], {}),
    ("independent", [U, U], {}),
]

CASES.append(("SingleContinuousDistribution.cdf", [ST("density", U), E("x")], {}))
CASES.append(("SingleContinuousDistribution.compute_cdf", [ST("density", U)], {}))
CASES.append(
    (
        "SingleContinuousDistribution.characteristic_function",
        [ST("density", U), E("x")],
        {},
    )
)
CASES.append(
    (
        "SingleContinuousDistribution.compute_characteristic_function",
        [ST("density", U)],
        {},
    )
)
CASES.append(
    (
        "SingleContinuousDistribution.moment_generating_function",
        [ST("density", U), E("x")],
        {},
    )
)
CASES.append(
    (
        "SingleContinuousDistribution.compute_moment_generating_function",
        [ST("density", U)],
        {},
    )
)
CASES.append(
    (
        "SingleContinuousDistribution.quantile",
        [ST("density", U), E("Rational(1, 2)")],
        {},
    )
)
CASES.append(("SingleContinuousDistribution.compute_quantile", [ST("density", U)], {}))
CASES.append(
    (
        "SingleContinuousDistribution.expectation",
        [ST("density", U), E("x"), E("x")],
        {},
    )
)
CASES.append(("SingleDiscreteDistribution.cdf", [ST("density", G), E("x")], {}))
CASES.append(("SingleDiscreteDistribution.compute_cdf", [ST("density", G)], {}))
CASES.append(
    (
        "SingleDiscreteDistribution.characteristic_function",
        [ST("density", G), E("x")],
        {},
    )
)
CASES.append(
    (
        "SingleDiscreteDistribution.compute_characteristic_function",
        [ST("density", G)],
        {},
    )
)
CASES.append(
    (
        "SingleDiscreteDistribution.moment_generating_function",
        [ST("density", G), E("x")],
        {},
    )
)
CASES.append(
    (
        "SingleDiscreteDistribution.compute_moment_generating_function",
        [ST("density", G)],
        {},
    )
)
CASES.append(
    ("SingleDiscreteDistribution.quantile", [ST("density", G), E("Rational(1, 2)")], {})
)
CASES.append(("SingleDiscreteDistribution.compute_quantile", [ST("density", G)], {}))
CASES.append(
    (
        "SingleDiscreteDistribution.expectation",
        [ST("density", G), E("x"), E("x"), True],
        {},
    )
)
CASES.append(("ContinuousPSpace.compute_cdf", [ST("pspace", U), U], {}))
CASES.append(
    ("ContinuousPSpace.compute_characteristic_function", [ST("pspace", U), U], {})
)
CASES.append(
    ("ContinuousPSpace.compute_moment_generating_function", [ST("pspace", U), U], {})
)
CASES.append(("ContinuousPSpace.compute_quantile", [ST("pspace", U), U], {}))
CASES.append(("ContinuousPSpace.compute_expectation", [ST("pspace", U), U, None], {}))
CASES.append(("ContinuousPSpace.compute_density", [ST("pspace", U), U], {}))
CASES.append(("SingleContinuousPSpace.compute_cdf", [ST("pspace", U), U], {}))
CASES.append(
    ("SingleContinuousPSpace.compute_characteristic_function", [ST("pspace", U), U], {})
)
CASES.append(
    (
        "SingleContinuousPSpace.compute_moment_generating_function",
        [ST("pspace", U), U],
        {},
    )
)
CASES.append(("SingleContinuousPSpace.compute_quantile", [ST("pspace", U), U], {}))
CASES.append(
    ("SingleContinuousPSpace.compute_expectation", [ST("pspace", U), U, None], {})
)
CASES.append(("SingleContinuousPSpace.compute_density", [ST("pspace", U), U], {}))
CASES.append(("SingleDiscretePSpace.compute_cdf", [ST("pspace", G), G], {}))
CASES.append(
    ("SingleDiscretePSpace.compute_characteristic_function", [ST("pspace", G), G], {})
)
CASES.append(
    (
        "SingleDiscretePSpace.compute_moment_generating_function",
        [ST("pspace", G), G],
        {},
    )
)
CASES.append(("SingleDiscretePSpace.compute_quantile", [ST("pspace", G), G], {}))
CASES.append(
    ("SingleDiscretePSpace.compute_expectation", [ST("pspace", G), G, None], {})
)
CASES.append(("SingleDiscretePSpace.compute_density", [ST("pspace", G), G], {}))
CASES.append(("FinitePSpace.compute_cdf", [ST("pspace", D), D], {}))
CASES.append(("FinitePSpace.compute_characteristic_function", [ST("pspace", D), D], {}))
CASES.append(
    ("FinitePSpace.compute_moment_generating_function", [ST("pspace", D), D], {})
)
CASES.append(("FinitePSpace.compute_quantile", [ST("pspace", D), D], {}))
CASES.append(("FinitePSpace.compute_expectation", [ST("pspace", D), D, None], {}))
CASES.append(("FinitePSpace.compute_density", [ST("pspace", D), D], {}))
CASES.append(("SingleFinitePSpace.compute_cdf", [ST("pspace", D), D], {}))
CASES.append(
    ("SingleFinitePSpace.compute_characteristic_function", [ST("pspace", D), D], {})
)
CASES.append(
    ("SingleFinitePSpace.compute_moment_generating_function", [ST("pspace", D), D], {})
)
CASES.append(("SingleFinitePSpace.compute_quantile", [ST("pspace", D), D], {}))
CASES.append(("SingleFinitePSpace.compute_expectation", [ST("pspace", D), D, None], {}))
CASES.append(("SingleFinitePSpace.compute_density", [ST("pspace", D), D], {}))

CASES.extend(
    [
        ("given", [U, R("Eq(Uniform('U',0,1), 1)")], {}),
        ("given", [U, R("Eq(Uniform('U',0,1), 0)")], {}),
        ("cdf", [U], {"evaluate": False}),
        ("cdf", [U], {"meijerg": True}),
        ("characteristic_function", [U], {"evaluate": False}),
        (
            "SingleContinuousDistribution.expectation",
            [ST("density", U), E("x"), E("x")],
            {"evaluate": False},
        ),
        (
            "SingleDiscreteDistribution.expectation",
            [ST("density", G), E("x"), E("x")],
            {"evaluate": False},
        ),
    ]
)
