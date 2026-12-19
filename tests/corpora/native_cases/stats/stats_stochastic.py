"""Stochastic process shapes built as real owned engine objects in C."""

from _native_case_types import ST, E, M, T


def process(name, *args):
    return ST("stats.stochastic_process_types." + name, *args)


def indexed(p, name, distribution, time=1):
    ps = ST("stats.stochastic_process.StochasticPSpace", E(name), p, distribution)
    return ST("stats.rv.RandomIndexedSymbol", ST("expr.Indexed", E(name), time), ps)


CASES = []
chains = [
    process("DiscreteMarkovChain", T("X"), [0, 1], M("((1/2,1/2),(1/4,3/4))")),
    process(
        "DiscreteMarkovChain", T("X"), [0, 1, 2], M("((1,0,0),(0,1,0),(1/4,1/4,1/2))")
    ),
    process("DiscreteMarkovChain", T("X"), [0, 1], M("((0,1),(1,0))")),
]
for p in chains:
    for method in (
        "communication_classes",
        "decompose",
        "canonical_form",
        "fundamental_matrix",
        "absorbing_probabilities",
        "absorbing_probabilites",
        "is_regular",
        "is_ergodic",
        "is_absorbing_chain",
        "fixed_row_vector",
    ):
        CASES.append(("DiscreteMarkovChain." + method, [p], {}))
    for condition_set in (False, True):
        CASES.append(
            (
                "DiscreteMarkovChain.stationary_distribution",
                [p],
                {"condition_set": condition_set},
            )
        )
    for state in (0, 1, 4, -1):
        CASES.append(("DiscreteMarkovChain.is_absorbing_state", [p, state], {}))
    CASES.append(("StochasticProcess.distribution", [p, 2], {}))
    CASES.append(("StochasticProcess.joint_distribution", [p, 0, 1], {}))

for matrix in (M("((-1,1),(2,-2))"), M("((0,0),(0,0))")):
    p = process("ContinuousMarkovChain", T("C"), [0, 1], matrix)
    CASES.append(("ContinuousMarkovChain.limiting_distribution", [p], {}))
    CASES.append(("ContinuousMarkovChain.transition_probabilities", [p, matrix], {}))
    CASES.append(("ContinuousMarkovChain.transition_probabilities", [p], {}))

specs = [
    (
        "BernoulliProcess",
        process("BernoulliProcess", T("B"), E("1/3"), 2, -1),
        "B",
        ST("stats.frv_types.BernoulliDistribution", E("1/3"), 2, -1),
    ),
    (
        "PoissonProcess",
        process("PoissonProcess", T("P"), 2),
        "P",
        ST("stats.drv_types.PoissonDistribution", 2),
    ),
    (
        "WienerProcess",
        process("WienerProcess", T("W")),
        "W",
        ST("stats.crv_types.NormalDistribution", 0, 1),
    ),
    (
        "GammaProcess",
        process("GammaProcess", T("G"), 2, 3),
        "G",
        ST("stats.crv_types.GammaDistribution", 3, E("1/2")),
    ),
]
for owner, p, name, dist in specs:
    rv = indexed(p, name, dist)
    for key in (1, 2, rv):
        CASES.append((owner + ".distribution", [p, key], {}))
    CASES.append((owner + ".simple_rv", [p, rv], {}))
    CASES.append(
        (owner + ".density", [p, rv if owner != "BernoulliProcess" else 2], {})
    )
    ps = ST("stats.stochastic_process.StochasticPSpace", E(name), p, dist)
    eq = ST("expr.Eq", rv, 0 if owner != "BernoulliProcess" else 2)
    CASES.append(("StochasticPSpace.probability", [ps, eq], {}))
    CASES.append(("StochasticPSpace.compute_expectation", [ps, rv], {}))
    query_owner = (
        "BernoulliProcess" if owner == "BernoulliProcess" else "CountingProcess"
    )
    CASES.append((query_owner + ".probability", [p, eq], {}))
    CASES.append((query_owner + ".expectation", [p, rv], {}))

p = specs[0][1]
CASES.append(("BernoulliProcess.distribution", [p], {}))
CASES.append(("BernoulliProcess.simple_rv", [p, E("z")], {}))
for p in chains[:1]:
    dist = ST("stats.rv.Distribution")
    rv = indexed(p, "X", dist)
    previous = indexed(p, "X", dist, 0)
    condition = ST("expr.Eq", previous, 0)
    CASES.append(
        ("MarkovProcess.probability", [p, ST("expr.Eq", rv, 0), condition], {})
    )
    CASES.append(("MarkovProcess.expectation", [p, rv, condition], {}))

for rates in (
    (1, 2),
    (E("1/2"), E("5/2")),
    (1, 1),
    (0, 3),
    (1.0, 2.0),
    (T("1"), T("2")),
):
    CASES.append(
        ("PoissonProcess.split", [process("PoissonProcess", T("P"), 3), *rates], {})
    )
