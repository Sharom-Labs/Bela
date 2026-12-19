"""Probability-space selector and RV-matching reference cases."""

from _native_case_types import ST, E, M, T


def r(home, name, *args):
    return ST("stats." + home + "." + name, *args)


ps = r(
    "drv",
    "SingleDiscretePSpace",
    E("g"),
    r("drv_types", "GeometricDistribution", E("Rational(1,2)")),
)
CASES = []
for domain in (E("Range(1, 4)"), E("FiniteSet(1, 2)"), E("Interval(0, 1)"), None):
    CASES.append(("DiscretePSpace.eval_prob", [ps, domain], {}))

dist = r(
    "joint_rv_types",
    "MultivariateNormalDistribution",
    M("((0,), (0,))"),
    M("((1,0),(0,1))"),
)
jps = r("joint_rv", "JointPSpace", E("j"), dist)
j = ST("MultivariateNormal", T("j"), [0, 0], [[1, 0], [0, 1]])
for index in (0, 1, -1, 2, 0.5):
    CASES.append(("JointPSpace.component_domain", [jps, index], {}))
CASES.append(("JointPSpace.marginal_distribution", [jps, 0], {}))
CASES.append(("JointPSpace.marginal_distribution", [jps, 0, 1], {}))
x = ST("expr.Indexed", j, 0)
for variables in (None, [], [x], [E("z")]):
    CASES.append(("JointPSpace.compute_expectation", [jps, x, variables], {}))
CASES.append(
    ("JointPSpace.compute_expectation", [jps, x], {"evaluate": True, "unused": True})
)

wishart = r("matrix_distributions", "WishartDistribution", 3, M("((1,),)"))
mps = r("matrix_distributions", "MatrixPSpace", E("w"), wishart, 1, 1)
w = ST("Wishart", T("w"), 3, [[1]])
model = r("random_matrix_models", "GaussianUnitaryEnsembleModel", E("g"), 2)
rps = r("random_matrix", "RandomMatrixPSpace", E("g"), model)
g = ST("GaussianUnitaryEnsemble", T("g"), 2)
for owner, space, value in [("MatrixPSpace", mps, w), ("RandomMatrixPSpace", rps, g)]:
    CASES.append((owner + ".compute_density", [space, value], {}))
    CASES.append((owner + ".compute_density", [space, E("x")], {}))
