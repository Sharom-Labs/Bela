"""Moment, joint/matrix distribution and ensemble cases for both adapters."""

from _native_case_types import ST, E, M, R, T

N = ST("Normal", T("N"), 0, 1)
U = ST("Uniform", T("U"), 0, 1)
D = ST("Die", T("D"), 6)
G = ST("GaussianUnitaryEnsemble", T("G"), 2)
MV = ST("MultivariateNormal", T("V"), [0, 0], [[1, 0], [0, 1]])
CASES = [
    ("moment", [N, 4], {}),
    ("moment", [N, 2], {"c": 1}),
    ("cmoment", [N, 4], {}),
    ("standard_deviation", [N], {}),
    ("entropy", [D], {}),
    ("entropy", [D], {"b": 2}),
    ("covariance", [N, N], {}),
    ("covariance", [N, U], {}),
    ("correlation", [N, N], {}),
    ("smoment", [N, 4], {}),
    ("skewness", [N], {}),
    ("kurtosis", [N], {}),
    ("factorial_moment", [ST("Poisson", T("P"), 3), 2], {}),
    ("median", [U], {}),
    ("median", [3], {}),
    ("coskewness", [N, N, N], {}),
    ("MultivariateNormal", [T("V"), [0, 0], [[1, 0], [0, 1]]], {}),
    ("MultivariateLaplace", [T("V"), [0, 0], [[1, 0], [0, 1]]], {}),
    ("MultivariateT", [T("V"), [0, 0], [[1, 0], [0, 1]], 3], {}),
    ("NormalGamma", [T("V"), 0, 1, 2, 3], {}),
    ("MultivariateBeta", [T("V"), 1, 2, 3], {}),
    ("MultivariateBeta", [T("V"), [1, 2, 3]], {}),
    ("MultivariateEwens", [T("V"), 3, 1], {}),
    (
        "GeneralizedMultivariateLogGamma",
        [T("V"), E("Rational(1,2)"), 2, [1, 2], [1, 2]],
        {},
    ),
    ("Multinomial", [T("V"), 3, E("Rational(1,2)"), E("Rational(1,2)")], {}),
    ("NegativeMultinomial", [T("V"), 3, [E("Rational(1,4)"), E("Rational(1,4)")]], {}),
    ("MatrixGamma", [T("V"), 2, 3, [[1, 0], [0, 1]]], {}),
    ("Wishart", [T("V"), 3, [[1, 0], [0, 1]]], {}),
    (
        "MatrixNormal",
        [T("V"), [[0, 0], [0, 0]], [[1, 0], [0, 1]], [[1, 0], [0, 1]]],
        {},
    ),
    (
        "MatrixStudentT",
        [T("V"), 3, [[0, 0], [0, 0]], [[1, 0], [0, 1]], [[1, 0], [0, 1]]],
        {},
    ),
    ("FiniteRV", [T("F"), {0: E("Rational(1,3)"), 1: E("Rational(2,3)")}], {}),
    ("DiscreteUniform", [T("D"), [1, 3, 5]], {}),
    ("Coin", [T("C")], {}),
    ("Coin", [T("C"), E("Rational(1,3)")], {}),
    ("marginal_distribution", [MV, 0], {}),
    ("joint_eigen_distribution", [G], {}),
    ("JointEigenDistribution", [R("Matrix([[Normal('N',0,1)]])")], {}),
    ("JointEigenDistribution", [M("((1,0),(0,2))")], {}),
    ("level_spacing_distribution", [G], {}),
]
CASES.append(("GaussianEnsemble", [T("M"), 2], {}))
CASES.append(("GaussianUnitaryEnsemble", [T("M"), 2], {}))
CASES.append(("GaussianOrthogonalEnsemble", [T("M"), 2], {}))
CASES.append(("GaussianSymplecticEnsemble", [T("M"), 2], {}))
CASES.append(("CircularEnsemble", [T("M"), 2], {}))
CASES.append(("CircularUnitaryEnsemble", [T("M"), 2], {}))
CASES.append(("CircularOrthogonalEnsemble", [T("M"), 2], {}))
CASES.append(("CircularSymplecticEnsemble", [T("M"), 2], {}))

CASES.extend(
    [
        ("MatrixGamma", [T("V"), 2, 3, [[1, 0], [0]]], {}),
        ("MatrixNormal", [T("V"), [1, 2], [[1, 0], [0]], [[1, 0], [0, 1]]], {}),
        ("MultivariateNormal", [T("V"), [1, 2], [[1, 0], [0]]], {}),
        ("Coin", [T("C"), 2], {}),
        ("FiniteRV", [T("F"), {0: 1}], {"check": True}),
        ("covariance", [N, N], {"evaluate": False}),
        ("moment", [N, 2], {"evaluate": False}),
        ("cmoment", [N, 2], {"evaluate": False}),
    ]
)
