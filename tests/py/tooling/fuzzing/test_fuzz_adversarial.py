"""Three independently dispatched backends, with a known exact counterexample."""

import os
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[4]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]

from just.fuzzing._fuzz_adversarial import FAMILIES, OPS, case
from just.fuzzing._fuzz_run import Driver
from just.fuzzing.hunt_adversarial import BACKENDS, classify, evaluate

PROVEN = "proven-by-exact-check"


def _assert_proof(result, expected):
    """None means the oracle abstains; otherwise each dotted field matches."""
    if expected is None:
        assert result is None
        return
    assert result is not None
    for path, value in expected.items():
        got = result
        for key in path.split("."):
            got = got[key]
        assert got == value, path


def test_adversarial_inventory():
    for op in OPS:
        for family in FAMILIES:
            c = case(853, 0, op, family)
            assert c == case(853, 0, op, family)
            assert c["slice"] == op and c["grammar"] == family
            assert c["desc"][1] == c["op"][1:]


def test_three_backends_run_the_known_euler_counterexample():
    c = case(853, 0, "dsolve", "regression-shapes")
    drivers = {b: Driver(5, dict(os.environ, BELA_FUZZ_BACKEND=b)) for b in BACKENDS}
    try:
        result = evaluate(drivers, c, 0)
    finally:
        for d in drivers.values():
            d.close()
    assert all(r["value"][0] == "ok" for r in result.values()), result
    assert classify("dsolve", result) == "refuted"
    assert result["reference"]["proof"]["obligation"] == "interval-derivative"
    for b in ("native", "dialect"):
        assert result[b]["proof"]["kind"] == "proven-by-exact-check"


def test_exact_limit_proof_does_not_read_the_isolated_value():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import piecewise_limit

    x = m.Symbol("x")
    e = m.Piecewise((x, x < 0), (1, m.Eq(x, 0)), (x + 3, True))
    assert (
        piecewise_limit(m, e, [x, 0], {"dir": "+"}, m.Integer(3))["kind"]
        == "proven-by-exact-check"
    )
    assert (
        piecewise_limit(m, e, [x, 0], {"dir": "+"}, m.Integer(1))["kind"] == "refuted"
    )
    assert (
        piecewise_limit(m, e, [x, 0], {"dir": "-"}, m.Integer(0))["kind"]
        == "proven-by-exact-check"
    )
    assert piecewise_limit(m, e, [x, 0], {"dir": "+-"}, m.Integer(1)) is None


def test_saved_limit_verdict_never_uses_backend_majority():
    from just.fuzzing.report_adversarial import verdicts

    c = case(863, 0, "limit", "regression-shapes")
    c["desc"] = [
        "table",
        "limit",
        0,
        [
            ["$s", "E", "Piecewise((x,x<-2),(1,Eq(x,-2)),(x+7,True))"],
            ["$s", "E", "x"],
            ["$s", "E", "-2"],
        ],
        {"dir": ["$s", "T", "-"]},
    ]
    outputs = {
        "native": {"value": ["ok", "Integer(5)"], "proof": None},
        "dialect": {"value": ["ok", "Integer(5)"], "proof": None},
        "reference": {"value": ["ok", "Integer(-2)"], "proof": None},
    }
    assert verdicts({"case": c, "backends": outputs}) == (
        set(outputs),
        {"native", "dialect"},
    )
    c["desc"][3][0][2] = "Piecewise((x,x<-2),(1,Eq(x,0)),(x+7,True))"
    assert verdicts({"case": c, "backends": outputs}) == (set(), set())


def test_portable_domain_and_rank_counterexamples():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation

    x = m.Symbol("x")
    assert (
        obligation(m, "python", "solveset", [m.csc(x), x], {}, m.S.EmptySet)["kind"]
        == "proven-by-exact-check"
    )
    assert (
        obligation(m, "python", "solveset", [m.sec(x), x], {}, m.FiniteSet(m.nan))[
            "kind"
        ]
        == "refuted"
    )
    a = m.Matrix([[0, 0], [x + 1, 2]])
    fake_q = m.Matrix([[0, 0], [1, 1]])
    proof = obligation(m, "python", "MatrixBase.QRdecomposition", [a], {}, (fake_q, a))
    assert proof["kind"] == "refuted" and proof["counterexample"]["support"] == 1
    # A NaN input is not a scalar matrix; do not turn the same support
    # obstruction into a wrong-answer verdict outside the operation domain.
    a[0, 0] = m.nan
    proof = obligation(m, "python", "MatrixBase.QRdecomposition", [a], {}, (fake_q, a))
    assert proof["kind"] == "outside-domain"


def test_parametric_polynomial_primitives_compare_without_cas_differentiation():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation

    x = m.Symbol("x")
    p = m.Symbol("p", integer=True)
    inp = p * (x - 2) ** 2
    got = p * x**3 / 3 - 2 * p * x**2 + 4 * p * x + 7 * p**2
    assert (
        obligation(m, "python", "rubi_integrate", [inp, x], {}, got)["kind"]
        == "proven-by-exact-check"
    )
    assert (
        obligation(m, "python", "rubi_integrate", [inp, x], {}, got + p * x)["kind"]
        == "unknown"
    )


def test_deferred_producer_is_not_a_value_disagreement():
    held = {
        "value": ["ok", "Integral(Symbol('x'), Tuple(Symbol('x')))"],
        "proof": {"kind": "unknown", "unknown_stages": {"producer-deferred": 1}},
    }
    evaluated = {
        "value": ["ok", "Mul(Rational(1, 2), Pow(Symbol('x'), Integer(2)))"],
        "proof": {"kind": "proven-by-exact-check"},
    }
    assert classify("rubi_integrate", dict.fromkeys(BACKENDS, held)) == "unavailable"
    assert (
        classify(
            "rubi_integrate", {"native": held, "dialect": held, "reference": evaluated}
        )
        == "dispatch-disagreement"
    )


def test_corpus_mutates_integer_inside_typed_object_without_relabeling():
    from just.fuzzing._fuzz_adversarial_corpus import variant

    c = {
        "kind": "table",
        "op": "@Widget.value",
        "arg": None,
        "desc": ["table", "Widget.value", 0, [["$OB", "Widget", [], {"field": 5}]], {}],
    }
    mutated = variant(c, 877)
    assert mutated == variant(c, 877)
    assert mutated["desc"][3][0][:3] == ["$OB", "Widget", []]
    assert mutated["desc"][3][0][3]["field"] != 5
    assert c["desc"][3][0][3]["field"] == 5


def test_infinite_complex_sum_checker_refutes_true_but_does_not_invent_facts():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import infinite_complex_sum

    fact = "is_extended_positive"
    n = m.Symbol("n", negative=True)
    e = m.oo + 1 / m.sqrt(2 * n)
    assert infinite_complex_sum(m, e, fact, True)["kind"] == "refuted"
    assert infinite_complex_sum(m, e, fact, False)["kind"] == "proven-by-exact-check"
    assert infinite_complex_sum(m, e, fact, None)["kind"] == "unknown"
    assert (
        infinite_complex_sum(m, m.oo + m.Symbol("x"), fact, True)["kind"] == "unknown"
    )


def test_state_space_cascade_verdict_separates_two_stages_from_three():
    from sympy import Matrix
    from sympy.physics.control import Series, StateSpace

    from just.fuzzing._fuzz_adversarial_oracle import state_space_series

    ss = StateSpace(*(Matrix([[v]]) for v in (-1, 1, 1, 0)))
    triple = Series(ss, ss, ss)
    wrong = Series(ss, ss).doit()
    good = StateSpace(
        Matrix([[-1, 0, 0], [1, -1, 0], [0, 1, -1]]),
        Matrix([1, 0, 0]),
        Matrix([[0, 0, 1]]),
        Matrix([[0]]),
    )
    assert state_space_series(triple, wrong)["kind"] == "refuted"
    assert state_space_series(triple, good)["kind"] == "proven-by-exact-check"


def test_saved_rubi_refinement_checks_actual_polynomial_not_form():
    from just.fuzzing._fuzz_saved_rubi import refinements

    c = case(853, 0, "rubi_integrate", "assumptions-branches")
    c["desc"][3][0][2] = "Symbol('p', integer=True)*((x-(2)))**1"
    good = "Mul(Rational(1, 2), Symbol('p', integer=True), Pow(Add(Symbol('x'), Integer(-2)), Integer(2)))"
    row = {
        "case": c,
        "backends": {
            "native": {"value": ["ok", "Integer(1)"], "proof": {"kind": "unknown"}},
            "dialect": {"value": ["ok", "Symbol('x').diff()"], "proof": None},
            "reference": {"value": ["ok", good], "proof": {"kind": "unknown"}},
        },
    }
    assert set(refinements(row)) == {"reference"}


def test_boolean_threshold_partition_checks_exact_finite_and_infinite_endpoints():
    import sympy as m

    from just.fuzzing._fuzz_boolean_partition import check

    x = m.Symbol("x", extended_real=True)
    source = m.Equivalent(x > 0, x > m.Rational(2, 3))
    correct = (x <= 0) | (x > m.Rational(2, 3))
    wrong = (x <= 0) | ((x < m.oo) & (x > m.Rational(2, 3)))
    assert check(m, source, correct)["kind"] == "proven-by-exact-check"
    assert check(m, source, wrong)["counterexample"]["at"] == "inf"
    x = m.Symbol("x", real=True)
    source = m.Xor(m.Ge(0, -x, evaluate=False), m.true, x > -1)
    wrong = (x >= 0) | (x < -1)
    assert check(m, source, wrong)["counterexample"]["at"] == "-1"


def test_entire_finite_input_cannot_attain_infinity():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation

    x = m.Symbol("x")
    n = m.Dummy("n")
    image = m.ImageSet(m.Lambda(n, n * m.pi - m.I * m.oo), m.S.Integers)
    assert (
        obligation(m, "python", "solveset", [m.sin(x) - m.oo, x], {}, image)["kind"]
        == "refuted"
    )
    assert (
        obligation(m, "python", "solveset", [m.cos(x) - m.zoo, x], {}, m.S.EmptySet)[
            "kind"
        ]
        == "proven-by-exact-check"
    )


def test_finite_offset_cannot_cancel_tanh_and_explicit_infinity():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation

    x, c = m.Symbol("x"), m.Symbol("c", finite=True)
    e = m.tanh(x) - c + m.zoo
    for result, expected in [
        (m.S.EmptySet, "proven-by-exact-check"),
        (m.FiniteSet(m.S.Zero), "refuted"),
    ]:
        assert (
            obligation(m, "python", "solveset", [e, x], {}, result)["kind"] == expected
        )


def test_unavailable_third_backend_does_not_hide_value_disagreement():
    outcomes = {
        "native": {"value": ["ok", "Integer(1)"], "proof": None},
        "dialect": {"value": ["timeout"], "proof": None},
        "reference": {"value": ["ok", "Integer(2)"], "proof": None},
    }
    assert classify("limit", outcomes) == "unresolved-value-or-form"


def test_missing_simple_pole_checker_requires_an_interior_residual():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import dropped_cotangent_pole

    x = m.Symbol("x")
    p = m.Symbol("p", positive=True)
    source = m.cot(p) / (x - 2) - 2401
    # The false primitive is deliberately correct at x=3; the checker
    # must move to another point, not conclude that the pole vanished.
    verdict = dropped_cotangent_pole(m, source, x, -2400 * x)
    assert verdict["kind"] == "refuted"
    assert verdict["counterexample"]["at"] == "4"
    valid = m.cot(p) * m.log(x - 2) - 2401 * x
    assert (
        dropped_cotangent_pole(m, source, x, valid)["kind"] == "proven-by-exact-check"
    )
    assert (
        dropped_cotangent_pole(
            m, source, x, valid.xreplace({m.log(x - 2): m.log(x - 3)})
        )
        is None
    )


def test_constant_sinc_branch_checker_keeps_parameter_zero_and_series_variable():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import constant_sinc_branch

    x, y = m.symbols("x y")
    original = m.Piecewise((m.sinc(y), x > 0), (x, True))
    args = [x, m.S.Zero, m.Integer(3)]
    hole = m.Piecewise((m.sin(y) / y, x > 0), (x, True))
    wrong_parameter = m.Piecewise((1 - y**2 / 6 + m.O(y**3), x > 0), (x, True))
    assert (
        constant_sinc_branch(m, original, args, original)["kind"]
        == "proven-by-exact-check"
    )
    assert (
        constant_sinc_branch(m, original, args, hole)["obligation"]
        == "sinc-constant-domain"
    )
    assert (
        constant_sinc_branch(m, original, args, wrong_parameter)["obligation"]
        == "sinc-series-variable"
    )


def test_shifted_high_degree_regions_require_exact_endpoint_and_open_boundary():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import shifted_polynomial_region

    x = m.Symbol("x")
    odd = 2**70 * (x - 4) ** 15 + 2 * (x - 4) + 1
    endpoint = m.CRootOf(odd, 0)
    proved = "proven-by-exact-check"
    assert (
        shifted_polynomial_region(m, odd > 0, x, m.Interval.open(endpoint, m.oo))[
            "kind"
        ]
        == proved
    )
    assert (
        shifted_polynomial_region(m, odd > 0, x, m.Interval(endpoint, m.oo))["kind"]
        == "unknown"
    )
    even = 2**70 * (x - 4) ** 14 + 2 * (x - 4) + 1
    assert shifted_polynomial_region(m, even > 0, x, m.S.Reals)["kind"] == proved


def _finite_plane_separate_scopes(m):
    x, y = m.symbols("x y")
    return [
        (x + y + m.zoo, {}, m.S.EmptySet, {"kind": PROVEN}),
        (x + y + m.zoo, {}, m.FiniteSet(-y + m.zoo), {"kind": "refuted"}),
        (m.sin(x), {}, m.FiniteSet(m.nan), {"obligation": "nonfinite-candidate"}),
        (x + y, {}, m.FiniteSet(-y), None),
        (x + m.zoo, {"domain": m.S.Integers}, m.S.EmptySet, None),
    ]


def _finite_plane_parameter_only_scalar_offsets(m):
    x, y = m.symbols("x y")
    expr = 10 * x + m.zoo * y + m.loggamma(y)
    return [
        (expr, {}, m.S.EmptySet, {"kind": PROVEN}),
        (expr, {}, m.FiniteSet(0), {"kind": "refuted"}),
        (x + m.zoo * y + m.loggamma(x), {}, m.S.EmptySet, None),
        (x + m.zoo * y + m.Function("f")(y), {}, m.S.EmptySet, None),
    ]


def _finite_plane_rational_poles_are_not_zeros(m):
    x, a = m.symbols("x a")
    f = 1 / (x + a) + x * a + m.oo
    return [
        (f, {}, m.S.EmptySet, {"kind": PROVEN}),
        (f, {}, m.FiniteSet(-a), {"kind": "refuted"}),
        (1 / (x + a) + x * a, {}, m.S.EmptySet, None),
    ]


@pytest.mark.parametrize(
    "build",
    [
        _finite_plane_separate_scopes,
        _finite_plane_parameter_only_scalar_offsets,
        _finite_plane_rational_poles_are_not_zeros,
    ],
    ids=lambda build: build.__name__.removeprefix("_finite_plane_"),
)
def test_solveset_nonfinite_summand_and_candidate_proofs_have_separate_scopes(build):
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import finite_plane_polynomial

    x = m.Symbol("x")
    for expr, options, candidate, expected in build(m):
        _assert_proof(finite_plane_polynomial(m, expr, x, options, candidate), expected)


def test_quaternion_exponential_oracle_distinguishes_nan_from_sinc_spelling():
    import sympy as m
    from sympy.algebras.quaternion import Quaternion

    from just.fuzzing._fuzz_adversarial_oracle import rational_quaternion_exponential

    q = Quaternion(0, 0, 0, 0)
    assert (
        rational_quaternion_exponential(m, q, Quaternion(1, m.nan, m.nan, m.nan))[
            "kind"
        ]
        == "refuted"
    )
    q = Quaternion(0, 2, 0, 0)
    got = Quaternion(m.cos(2), 2 * m.sinc(2), 0, 0)
    assert rational_quaternion_exponential(m, q, got)["kind"] == "proven-by-exact-check"


def test_legacy_qr_dispatch_checks_dimension_on_pinned_sympy():
    c = {
        "kind": "matrix",
        "op": "QRdecomposition",
        "desc": [
            "matrix",
            2,
            3,
            [["sym", "x"], ["int", 1], ["int", 2], ["int", 1], ["int", 0], ["int", 3]],
        ],
        "arg": None,
        "raw_reference": True,
    }
    driver = Driver(5, dict(os.environ, BELA_FUZZ_BACKEND="reference"))
    try:
        row = driver.run(0, c, sides=("sympy",))
    finally:
        driver.close()
    assert row["result_check"]["obligation"] == "qr-orthonormality-rank"


def test_rational_qr_checks_values_without_fixing_column_orientation():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation

    a = m.Matrix([[3, 4], [4, 3]])
    q = m.Matrix([[3, -4], [4, 3]]) / 5
    r = m.Matrix([[5, m.Rational(24, 5)], [0, -m.Rational(7, 5)]])
    assert (
        obligation(m, "python", "MatrixBase.QRdecomposition", [a], {}, (q, r))["kind"]
        == "proven-by-exact-check"
    )
    assert (
        obligation(m, "python", "MatrixBase.QRdecomposition", [a], {}, (-q, -r))["kind"]
        == "proven-by-exact-check"
    )
    assert (
        obligation(m, "python", "MatrixBase.QRdecomposition", [a], {}, (-q, r))[
            "obligation"
        ]
        == "qr-reconstruction"
    )


def test_certified_qr_orientation_difference_is_not_a_value_disagreement():
    outcomes = {
        side: {
            "value": ["ok", f"factorization-{side}"],
            "proof": {"kind": "proven-by-exact-check"},
        }
        for side in BACKENDS
    }
    assert classify("QRdecomposition", outcomes) == "proved-equivalent"
    assert classify("MatrixBase.QRdecomposition", outcomes) == "proved-equivalent"
    outcomes["reference"]["proof"] = {"kind": "unknown"}
    assert classify("QRdecomposition", outcomes) == "unresolved-value-or-form"


def test_fractional_germ_refutation_uses_a_noninteger_interior_point():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation

    x, k, r = m.Symbol("x"), m.Symbol("k", integer=True), m.Symbol("r", real=True)
    e = k**x * m.frac(x / r)
    for at, ratio in [(m.Integer(1), "2/3"), (m.Integer(3), "2")]:
        out = obligation(
            m, "python", "limit", [e, x, at], {"dir": "+-"}, k**at * at / r
        )
        assert out["obligation"] == "fractional-part-floor-at-limit"
        assert out["counterexample"]["r"] == ratio
        assert (
            obligation(m, "python", "limit", [e, x, at], {}, k**at * m.frac(at / r))[
                "kind"
            ]
            == "unknown"
        )


def test_assumption_abstention_does_not_hide_explicit_fact_conflicts():
    def verdict(value, *, proof=None):
        return classify(
            "assumptions",
            {
                "native": {"value": ["ok", "[False, None]"], "proof": None},
                "reference": {"value": ["ok", value], "proof": proof},
            },
        )

    assert verdict("[None, True]") == "assumptions-abstention"
    assert verdict("[True, None]") == "unresolved-value-or-form"
    assert verdict("[False]") == "unresolved-value-or-form"
    assert verdict("[None, True]", proof={"kind": "refuted"}) == "refuted"


def test_g2_order_uses_the_least_positive_period():
    from sympy.liealgebras.weyl_group import WeylGroup

    from just.fuzzing._fuzz_adversarial_oracle import g2_order

    group = WeylGroup("G2")
    for word, expected in [
        ("r1*r1", 1),
        ("r2*r1", 6),
        ("r1*r2*r1*r2", 3),
        ("r1*r2*r1", 2),
    ]:
        assert g2_order(group, word, expected)["kind"] == "proven-by-exact-check"
        assert g2_order(group, word, 2 * expected)["kind"] == "refuted"


def test_positive_scalar_quaternion_logarithm_has_zero_vector_part():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation

    q = m.Quaternion(3, 0, 0, 0)
    for result, expected in [
        (m.Quaternion(m.log(3), 0, 0, 0), "proven-by-exact-check"),
        (m.Quaternion(m.log(3), m.nan, m.nan, m.nan), "refuted"),
    ]:
        assert (
            obligation(m, "python", "Quaternion.log", [q], {}, result)["kind"]
            == expected
        )


def test_e_first_reflection_checks_exact_entries_and_its_square():
    import sympy as m
    from sympy.liealgebras.weyl_group import WeylGroup

    from just.fuzzing._fuzz_adversarial_oracle import e_reflection_matrix

    for rank in (6, 7, 8):
        group = WeylGroup(f"E{rank}")
        v = m.Matrix([1, -1, -1, -1, -1, -1, -1, 1]) / 2
        reflection = m.eye(8) - v * v.T
        assert (
            e_reflection_matrix(m, group, "r1", reflection)["kind"]
            == "proven-by-exact-check"
        )
        assert (
            e_reflection_matrix(m, group, "r1*r1", m.eye(8))["kind"]
            == "proven-by-exact-check"
        )
        assert (
            e_reflection_matrix(m, group, "r1*r1*r1", reflection)["kind"]
            == "proven-by-exact-check"
        )
        assert (
            e_reflection_matrix(m, group, "r1*r1*r1*r1", reflection)["kind"]
            == "refuted"
        )
        reflection[7, 7] += 1
        assert (
            e_reflection_matrix(m, group, "r1", reflection)["obligation"]
            == "weyl-e-reflection-entry"
        )


def test_permutation_normality_checks_conjugation_not_commutativity():
    from sympy.combinatorics.named_groups import CyclicGroup, SymmetricGroup

    from just.fuzzing._fuzz_adversarial_oracle import group_normality

    subgroup = CyclicGroup(3)
    assert (
        group_normality(subgroup, SymmetricGroup(3), True, True)["kind"]
        == "proven-by-exact-check"
    )
    proof = group_normality(subgroup, SymmetricGroup(4), False, True)
    assert proof["kind"] == "refuted" and proof["counterexample"]["expected"] is False


def test_matrix_element_rank_counts_remaining_axes():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation

    matrix = m.MatrixSymbol("M", 2, 3)
    assert (
        obligation(m, "python", "get_rank", [matrix[0, 1]], {}, 0)["kind"]
        == "proven-by-exact-check"
    )
    assert (
        obligation(m, "python", "get_rank", [matrix[0, 1]], {}, 2)["kind"] == "refuted"
    )
    assert obligation(m, "python", "get_rank", [matrix], {}, 2)["kind"] == "unknown"


def test_density_certificate_reconstructs_the_operator_not_just_weights():
    import sympy as m
    from sympy.physics.quantum.density import Density
    from sympy.physics.quantum.qubit import Qubit

    from just.fuzzing._fuzz_adversarial_oracle import density_projector

    rho = m.ones(2) / 2
    state = Qubit(0) + Qubit(1)
    assert (
        density_projector(m, rho, Density(((state / m.sqrt(2)).expand(), 1)))["kind"]
        == "proven-by-exact-check"
    )
    proof = density_projector(m, rho, Density((state, 1)))
    assert proof["kind"] == "refuted"
    assert proof["counterexample"]["returned"] == "1"


def test_asech_branch_witness_refutes_only_the_opposite_sign():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation

    x = m.Symbol("x")
    wrong = -1 / (x * m.sqrt(1 - x**2))
    corrected = -m.sqrt(1 / (x + 1)) / (x * m.sqrt(1 - x))
    args = [m.asech(x), 1]
    assert obligation(m, "python", "asech.fdiff", args, {}, wrong)["kind"] == "refuted"
    assert (
        obligation(m, "python", "asech.fdiff", args, {}, corrected)["scope"]
        == "principal-asech-derivative-germ"
    )


def test_dense_subtraction_ignores_the_polynomial_carrier():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import dmp_sub_ground

    x = m.Symbol("x")
    p = m.Poly(x + 2, x).rep
    q = m.Poly(x + 4, x).rep
    assert dmp_sub_ground(p, -2, q)["kind"] == "proven-by-exact-check"
    assert dmp_sub_ground(p, -2, p)["kind"] == "refuted"


# Each case returns (original, candidate, kind) checks; kind None means the
# proof must abstain.
def _propositional_relational_assignments(m):
    a, b, x = m.symbols("a b x")
    return [
        (m.Implies(a, b), ~a | b, PROVEN),
        (a & b, a | b, "refuted"),
        ((x < 0) & (x > 0), m.false, None),
    ]


def _propositional_infinite_threshold_finite_affine_change(m):
    x, a = m.symbols("x a")
    original = m.Ge(-x / 7 + 1, m.oo, evaluate=False)
    correct = m.Le(x, -m.oo, evaluate=False)
    wrong = m.Lt(x, -m.oo, evaluate=False)
    return [(a | original, a | correct, PROVEN), (a | original, a | wrong, None)]


def _propositional_comparison_complements_preserve_domain(m):
    x, y, r = m.symbols("x y r")
    relation = y / r < m.Rational(9, 2)
    eq = m.Eq(x, x + 1, evaluate=False)
    original = m.Equivalent(relation, eq, evaluate=False)
    cnf = (relation | eq.negated) & (eq | relation.negated)
    excluded_middle = m.Basic.__new__(m.Or, relation, relation.negated)
    return [
        (original, cnf, PROVEN),
        (original, ~relation | eq, None),
        (excluded_middle, m.true, None),
    ]


def _propositional_complements_share_scaled_infinite_threshold(m):
    x, y = m.symbols("x y")
    a = m.Le(x / 2, m.oo, evaluate=False)
    b = m.Lt(y, 1, evaluate=False)
    high = m.Gt(x, m.oo, evaluate=False)
    low = m.Le(x, m.oo, evaluate=False)
    return [
        (m.Xor(a, b), (high & b) | (low & b.negated), PROVEN),
        (m.Xor(a, b), (low & b) | (high & b.negated), None),
    ]


def _propositional_infinite_threshold_powers_and_unbounded_offsets(m):
    x, y = m.symbols("x y")
    k = m.Symbol("k", integer=True)
    t = m.Symbol("t", extended_real=True)

    def gt(a):
        return m.Gt(a, m.oo, evaluate=False)

    return [
        (gt(x + k), gt(x), PROVEN),
        (gt(12 * x**2), gt(x**2), PROVEN),
        (gt(12 * x**2), gt(x), None),
        (gt(y + t), gt(y), None),
    ]


def _propositional_finite_exact_bounds_keep_domain(m):
    x, y, q = m.symbols("x y q")
    a = m.Le(m.Float("-0.0"), x + y + 2, evaluate=False)
    b = m.Ge(x + y, -2, evaluate=False)
    return [
        (m.Implies(a, q), b.negated | q, PROVEN),
        (m.Implies(a, q), ~q | b, None),
        (a, m.Ge(x + y, -3, evaluate=False), None),
    ]


def _propositional_infinite_threshold_dyadic_scale_real_constant(m):
    x, q = m.symbols("x q")
    a = m.Le(m.Float("-0.5") * x + m.E, m.oo, evaluate=False)
    b = m.Ge(x, -m.oo, evaluate=False)
    return [
        (m.Implies(a, q), b.negated | q, PROVEN),
        (m.Implies(a, q), b | q, None),
    ]


@pytest.mark.parametrize(
    "build",
    [
        _propositional_relational_assignments,
        _propositional_infinite_threshold_finite_affine_change,
        _propositional_comparison_complements_preserve_domain,
        _propositional_complements_share_scaled_infinite_threshold,
        _propositional_infinite_threshold_powers_and_unbounded_offsets,
        _propositional_finite_exact_bounds_keep_domain,
        _propositional_infinite_threshold_dyadic_scale_real_constant,
    ],
    ids=lambda build: build.__name__.removeprefix("_propositional_"),
)
def test_propositional_proof_does_not_refute_infeasible_relational_assignments(build):
    import sympy as m

    from just.fuzzing._fuzz_boolean_partition import propositional

    for original, candidate, kind in build(m):
        result = propositional(m, original, candidate)
        assert (result and result["kind"]) == kind, (original, candidate)


def test_exponential_fractional_germ_checks_legacy_positional_direction():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation

    x, k, r = m.Symbol("x"), m.Symbol("k", integer=True), m.Symbol("r", real=True)
    for p, difference in [(-1, "8"), (1, "32")]:
        expr = 16 * r**p * m.frac(m.E * x**2 / r) / k**x
        wrong = 16 * r ** (p - 1) * m.E / k
        proof = obligation(m, "python", "limit", [expr, x, m.S.One, "+-"], {}, wrong)
        assert proof["obligation"] == "fractional-part-exponential-floor"
        assert proof["counterexample"]["difference"] == difference


def test_power_limit_witness_specializes_the_parameter_not_the_germ():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation

    x, a = m.symbols("x a")
    numerator = x**a - a**x
    for denominator, wrong in (
        (x**x - a**a, m.S.NegativeOne),
        (x - a, m.oo * m.sign(a**a - m.exp(a * m.log(a)))),
    ):
        result = obligation(
            m, "python", "limit", [numerator / denominator, x, a], {}, wrong
        )
        assert result["obligation"] == "symbolic-power-leading-term"
        assert result["counterexample"]["expected"] == 1


def test_logarithmic_integral_germ_checks_the_requested_order():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation

    x = m.Symbol("x")
    L = m.log(x)
    ratio = L * m.li(x) / x
    for expr, expected in [
        (ratio - 1, 0),
        (L * (ratio - 1), 1),
        (L**2 * (ratio - 1 - 1 / L), 2),
    ]:
        args = [expr, x, m.oo]
        assert (
            obligation(m, "python", "limit", args, {}, m.Integer(expected))["kind"]
            == "proven-by-exact-check"
        )
        assert (
            obligation(m, "python", "limit", args, {}, m.Integer(-1))["kind"]
            == "refuted"
        )


def test_piecewise_germ_excludes_isolated_parameter_equalities():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation

    x, r = m.Symbol("x"), m.Symbol("r", real=True)
    for condition, expected in [(m.Eq(x, r), 0), (m.Ne(x, r), 1)]:
        expr = m.Piecewise((1, condition), (0, True))
        args = [expr, x, m.S.Zero, "+-"]
        assert (
            obligation(m, "python", "limit", args, {}, m.Integer(expected))["kind"]
            == "proven-by-exact-check"
        )
        assert (
            obligation(m, "python", "limit", args, {}, m.Integer(1 - expected))["kind"]
            == "refuted"
        )


def test_secant_certificate_does_not_erase_genuine_cosine_roots():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import secant_roots

    x, y = m.symbols("x y")
    cosine = m.Float("-0.4") * (x + y) * m.cos(x)
    expr = m.sec(x) / (-2.5 / ((x + y) * m.cos(x)))
    assert secant_roots(m, expr, x, [-y])["kind"] == "proven-by-exact-check"
    proof = secant_roots(m, expr, x, [-y, m.Float("1.5707963267948966")])
    assert proof["obligation"] == "secant-pole-adjacent-candidate"
    assert secant_roots(m, cosine, x, [-y, m.pi / 2]) is None


def test_secant_primitive_checks_the_returned_branch_condition():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import secant_primitive

    x = m.Symbol("x")
    c = m.Rational(3, 4)
    root = m.sqrt(16 * x * x - 9)
    body = root - 3 * m.acos(c / x)
    good = m.Piecewise((body, x > c))
    wrong = m.Piecewise((body, (x > -c) & (x < c)))
    assert (
        secant_primitive(m, "manualintegrate", root / x, x, good)["kind"]
        == "proven-by-exact-check"
    )
    proof = secant_primitive(m, "manualintegrate", root / x, x, wrong)
    assert proof["obligation"] == "secant-substitution-branch"
    assert proof["counterexample"]["at"] == "-3/8"


def test_laurent_certificate_checks_fraction_and_residue_polynomials():
    import sympy as m
    from sympy.integrals.risch import DifferentialExtension

    from just.fuzzing._fuzz_adversarial_oracle import laurent_double_poles
    from just.fuzzing.hunt_adversarial import BACKENDS, classify

    x, t = m.symbols("x t")
    tower = DifferentialExtension(extension={"D": [m.Poly(1, x), m.Poly(1, t)]})

    def poly(expr):
        return m.Poly(expr, t)

    f = t**2 - 1
    args = (m, poly(36), poly((t - 2) * f**2), poly(f), 2, tower)
    p = poly(-4 * t**3 - 8 * t**2 - 8 * t - 16)
    q = poly(f**2)
    jets = [poly(-3 * t - 6), poly(2 * t - 2)]
    assert laurent_double_poles(*args, (p, q, jets))["kind"] == "proven-by-exact-check"
    for zero_jets in ([], [poly(0), poly(0)]):
        proof = laurent_double_poles(
            m, poly(0), *args[2:], (poly(0), poly(1), zero_jets)
        )
        assert proof["kind"] == "outside-domain"
        assert (
            classify(
                "risch.laurent_series", {side: {"proof": proof} for side in BACKENDS}
            )
            == "outside-mathematical-domain"
        )
    assert (
        laurent_double_poles(m, poly(0), *args[2:], (poly(0), poly(1), zero_jets))[
            "kind"
        ]
        == "outside-domain"
    )
    assert (
        laurent_double_poles(*args, (p, q, [jets[0], poly(0)]))["obligation"]
        == "laurent-jet-evaluation"
    )
    assert (
        laurent_double_poles(*args, (p, q * poly(t + 1), jets))["obligation"]
        == "laurent-principal-fraction"
    )


def test_saved_retry_retains_mutation_and_deduplicates(tmp_path):
    import json

    from just.fuzzing.hunt_adversarial import saved_disagreements

    case = {
        "kind": "expr",
        "op": "limit",
        "desc": ["int", 1],
        "arg": ["0", "+"],
        "grammar": "historical-mutation",
    }
    native = {"value": ["ok", "Integer(1)"], "proof": None}
    reference = {"value": ["ok", "Integer(2)"], "proof": None}
    row = {
        "case": case,
        "backends": {"native": native, "dialect": native, "reference": reference},
    }
    ledger = tmp_path / "cases.jsonl"
    ledger.write_text(
        "\n".join(
            map(
                json.dumps,
                [
                    row,
                    row,
                    {**row, "backends": {"native": native, "reference": native}},
                ],
            )
        )
        + "\n"
    )
    assert list(saved_disagreements([ledger])) == [dict(case, raw_reference=True)]


def _set_order_equal_parameter_and_open_endpoints(m):
    p = m.Symbol("p", positive=True)
    left, right = m.Interval(0, 1), m.Interval.Ropen(0, p)
    correct = m.Intersection(left, m.Interval(p, m.oo), evaluate=False)
    strict = m.Intersection(left, m.Interval.open(p, m.oo), evaluate=False)
    return [
        ("set_complement", left, right, correct, {"kind": PROVEN}),
        ("set_complement", left, right, strict, {"kind": "refuted"}),
    ]


def _set_order_two_endpoints_in_the_same_open_cell(m):
    p, q = m.symbols("p q", positive=True)
    left, right = m.Interval.Ropen(0, p), m.Interval.Lopen(q, m.oo)
    correct = m.Intersection(left, right, evaluate=False)
    refuted = {"kind": "refuted", "counterexample.expected": True}
    return [
        ("set_intersect", left, right, correct, {"kind": PROVEN}),
        ("set_intersect", left, right, m.S.EmptySet, refuted),
    ]


@pytest.mark.parametrize(
    "build",
    [
        _set_order_equal_parameter_and_open_endpoints,
        _set_order_two_endpoints_in_the_same_open_cell,
    ],
    ids=lambda build: build.__name__.removeprefix("_set_order_"),
)
def test_set_order_cells_include_equal_parameter_and_open_endpoints(build):
    import sympy as m

    from just.fuzzing._fuzz_set_partition import check

    for op, left, right, result, expected in build(m):
        _assert_proof(check(m, op, left, right, result), expected)


def test_legacy_to_cnf_dispatch_certifies_boolean_value():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation

    a, b = m.symbols("a b")
    assert (
        obligation(m, "python", "to_cnf", [m.Implies(a, b)], {}, ~a | b)["kind"]
        == "proven-by-exact-check"
    )
    assert (
        obligation(m, "python", "to_cnf", [m.Implies(a, b)], {}, a | b)["kind"]
        == "refuted"
    )


@pytest.mark.parametrize("slope", [3, 4])
def test_affine_radical_primitive_checks_the_principal_branch(slope):
    import sympy as m

    from just.fuzzing._fuzz_affine_radical import check

    x = m.Symbol("x")
    d = 2 - slope * x
    f = x / m.sqrt(d)
    p = -2 * (slope * x + 4) / (3 * slope**2)
    correct = p * m.sqrt(d)
    wrong = m.Piecewise(
        (p * m.I * m.sqrt(-d), m.Abs(x) > m.Rational(2, slope)), (correct, True)
    )
    assert check(m, f, x, correct)["kind"] == "proven-by-exact-check"
    proof = check(m, f, x, wrong)
    assert proof["kind"] == "refuted"
    witness = proof["counterexample"]
    x0 = m.Rational(witness["at"])
    assert x0 < -m.Rational(2, slope)
    assert m.Rational(witness["expected_scaled"]) == x0
    assert m.Rational(witness["returned_scaled"][0]) == -x0
    assert check(m, f, x, p * m.sqrt(d + 1)) is None


def _meijer_lost_sign_in_inverse_functions(m):
    x, a = m.symbols("x a")
    c = m.sqrt(3)
    arcsinh = 1 / (x * m.sqrt(x * x + 3))
    radical = 1 / m.sqrt(a * a - x * x)
    branches = m.Piecewise(
        (-m.I * m.acosh(x / a), m.Abs(x * x / (a * a)) > 1), (m.asin(x / a), True)
    )
    return [
        (
            arcsinh,
            -m.asinh(c / x) / c,
            {
                "kind": "refuted",
                "counterexample.expected_derivative": "-1/2",
                "counterexample.returned_derivative": "1/2",
            },
        ),
        (
            radical,
            branches,
            {"kind": "refuted", "counterexample.returned_derivative": -1},
        ),
    ]


def _meijer_logarithmic_arcsine_zero_parameter(m):
    a, x = m.symbols("a x")
    s = m.sqrt(a * a - x * x)
    candidate = -m.I * m.log(-2 * x + 2 * m.I * s)
    default = x * m.log(x) / m.sqrt(-x * x)
    valid = m.Piecewise((candidate, m.Ne(a * a, 0)), (default, True))
    invalid = m.Piecewise((candidate, m.Ne(a * a, 0)), (-default, True))
    return [(1 / s, valid, {"kind": PROVEN}), (1 / s, invalid, None)]


def _meijer_cubic_gamma_sheet(m):
    x = m.Symbol("x")
    q = m.Rational(1, 3)
    z = -(x**3)
    scale = m.gamma(q) / (9 * m.gamma(q + 1))
    f = m.exp(-z)
    regular = scale * x * z ** (-q) * m.lowergamma(q, z)
    lifted = (
        scale * m.exp(-m.I * m.pi * q) * m.lowergamma(q, x**3 * m.exp_polar(m.I * m.pi))
    )
    return [
        (f, regular, {"kind": PROVEN}),
        (f, lifted, {"kind": "refuted", "counterexample.at": "I"}),
        (f, 2 * lifted, None),
    ]


def _meijer_cubic_reciprocal_radical_negative_branch(m):
    x = m.Symbol("x")
    c = m.Integer(3)
    u = m.sqrt(1 + x**2 / c**2)
    integrand = 1 / (x**3 * m.sqrt(x**2 + c**2))
    quarter = m.Rational(1, 4)
    exact = (
        m.log(u + 1) / 4 - m.log(u - 1) / 4 - quarter / (u + 1) - quarter / (u - 1)
    ) / c**3
    wrong = m.asinh(c / x) / (2 * c**3) - m.sqrt(1 + c**2 / x**2) / (2 * c**2 * x)
    return [
        (integrand, exact, {"kind": PROVEN}),
        (integrand, wrong, {"counterexample.at": "-3"}),
        (integrand, 2 * exact, None),
    ]


@pytest.mark.parametrize(
    "build",
    [
        _meijer_lost_sign_in_inverse_functions,
        _meijer_logarithmic_arcsine_zero_parameter,
        _meijer_cubic_gamma_sheet,
        _meijer_cubic_reciprocal_radical_negative_branch,
    ],
    ids=lambda build: build.__name__.removeprefix("_meijer_"),
)
def test_meijer_sign_primitive_refutes_lost_sign_in_inverse_functions(build):
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import meijer_sign_primitive

    x = m.Symbol("x")
    for integrand, primitive, expected in build(m):
        _assert_proof(meijer_sign_primitive(m, integrand, x, primitive), expected)


def _radical_root_annihilator_and_isolation(m, x):
    f = m.Poly(x**4 - 4 * x**2 + 2, x)
    a, b = m.sqrt(2 + m.sqrt(2)), m.sqrt(2 - m.sqrt(2))
    g = m.Poly((x**2 - 2) ** 2, x)
    return [
        (f, dict.fromkeys([a, -a, b, -b], 1), {"kind": PROVEN}),
        (f, {a: 1}, None),
        # A separated candidate is a refutation, unlike an incomplete list.
        (f, {m.sqrt(2): 1}, {"kind": "refuted"}),
        (g, {m.sqrt(2): 3}, {"kind": "refuted"}),
        (g, {m.sqrt(2): 2, -m.sqrt(2): 2}, {"kind": PROVEN}),
        (g, {m.sqrt(2): 1, -m.sqrt(2): 2}, None),
    ]


def _radical_root_principal_negative_cube_root(m, x):
    positive_real = m.root(2, 3)
    upper = m.Pow(-2, m.Rational(1, 3), evaluate=False)
    lower = positive_real * (1 - m.I * m.sqrt(3)) / 2
    roots = {upper: 1, lower: 1, -positive_real: 1}
    return [(m.Poly(x**3 + 2, x), roots, {"kind": PROVEN})]


def _radical_root_arctangent_half_angles(m, x):
    angle = m.atan(m.sqrt(2)) / 2
    a, b = m.sin(angle), m.cos(angle)
    f = m.Poly(6 * x**4 - 6 * x**2 + 1, x)
    return [
        (f, dict.fromkeys([a, -a, b, -b], 1), {"kind": PROVEN}),
        (m.Poly(x - 1, x), {a: 1}, {"kind": "refuted"}),
    ]


@pytest.mark.parametrize(
    "build",
    [
        _radical_root_annihilator_and_isolation,
        _radical_root_principal_negative_cube_root,
        _radical_root_arctangent_half_angles,
    ],
    ids=lambda build: build.__name__.removeprefix("_radical_root_"),
)
def test_radical_root_annihilator_and_isolation_are_both_required(build):
    import sympy as m

    from just.fuzzing._fuzz_algebraic_roots import check

    pytest.importorskip("flint")
    for poly, roots, expected in build(m, m.Symbol("x")):
        _assert_proof(check(m, poly, [], {}, roots), expected)


def test_qr_outside_domain_requires_explicit_nonfinite_entries_on_all_backends():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation

    op = "MatrixBase.QRdecomposition"
    proof = obligation(m, "python", op, [m.Matrix([[m.nan]])], {}, (None, None))
    assert proof["kind"] == "outside-domain"
    matrix = m.Matrix([[m.Add(m.Symbol("x"), m.oo, evaluate=False)]])
    assert obligation(m, "python", op, [matrix], {}, (None, None))["kind"] == "unknown"
    left = {"value": ["ok", "Q1"], "proof": proof}
    right = {"value": ["ok", "Q2"], "proof": proof}
    outcomes = {"native": left, "dialect": left, "reference": right}
    assert classify(op, outcomes) == "outside-mathematical-domain"
    outcomes["native"] = dict(left, proof=None)
    assert classify(op, outcomes) == "unresolved-value-or-form"


def test_biquadratic_half_angle_checks_correlated_terms_exactly():
    import sympy as m

    from just.fuzzing._fuzz_biquadratic import half_angle_form

    u = m.atan(1 / m.sqrt(95)) / 2
    c, s = m.cos(u), m.sin(u)
    scale = m.root(6, 4) / 2
    root = m.Add(-scale * c, -scale * s, -m.I * scale * c, m.I * scale * s)
    assert half_angle_form(m, root, [6, 0, -1, 0, 4]) is not None
    assert half_angle_form(m, root, [7, 0, -1, 0, 4]) is None


def test_raw_boolean_witness_preserves_the_input_before_equality_construction():
    import sympy as m

    from just.fuzzing._fuzz_raw_boolean import check

    x = m.Symbol("x")
    desc = ["rel", "Eq", ["sym", "x"], ["add", ["sym", "x"], ["int", 2]]]
    proof = check(m, desc, m.false)
    assert proof["kind"] == "refuted"
    assert proof["counterexample"]["assignment"] == {"x": "inf"}
    assert check(m, desc, m.Eq(x, x + 2, evaluate=False)) is None
    real = ["rel", "Eq", ["sym", "r"], ["add", ["sym", "r"], ["int", 2]]]
    assert check(m, real, m.false) is None
    undefined = ["rel", "Eq", ["sub", ["sym", "x"], ["sym", "x"]], ["int", 0]]
    assert check(m, undefined, m.true) is None


def test_raw_boolean_checks_bounded_integer_powers_and_rational_scales():
    import sympy as m

    from just.fuzzing._fuzz_raw_boolean import check

    desc = [
        "rel",
        "Le",
        ["pow", ["div", ["sym", "x"], ["int", 2]], ["int", 2]],
        ["int", 1],
    ]
    proof = check(m, desc, m.true)
    assert proof["counterexample"] == {
        "assignment": {"x": "inf"},
        "expected": False,
        "returned": True,
    }
    assert check(m, desc, m.Abs(m.Symbol("x")) <= 2) is None


def test_saved_retry_can_include_partially_adjudicated_disagreements(tmp_path):
    import json

    from just.fuzzing.hunt_adversarial import saved_disagreements

    c = {"kind": "expr", "op": "simplify", "desc": ["int", 1], "arg": None}
    wrong = {"value": ["ok", "Integer(2)"], "proof": {"kind": "refuted"}}
    unchecked = {"value": ["ok", "Integer(1)"], "proof": None}
    ledger = tmp_path / "partial.jsonl"
    ledger.write_text(
        json.dumps({"case": c, "backends": {"native": unchecked, "reference": wrong}})
        + "\n"
    )
    assert list(saved_disagreements([ledger])) == []
    assert list(saved_disagreements([ledger], include_partial=True)) == [
        dict(c, raw_reference=True)
    ]


def test_one_row_qr_uses_the_principal_complex_power_modulus():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import one_row_power_qr

    y = m.Symbol("y")
    z = (-m.Rational(3, 2)) ** y
    norm = m.Rational(3, 2) ** m.re(y) * m.exp(-m.pi * m.im(y))
    a = m.Matrix([[z, 2]])
    q = m.Matrix([[z / norm]])
    assert (
        one_row_power_qr(m, a, q, m.Matrix([[norm, 2 * norm / z]]))["kind"]
        == "proven-by-exact-check"
    )
    assert one_row_power_qr(m, a, q, m.Matrix([[norm, norm / z]])) is None


@pytest.mark.parametrize("power", [2, 3])
def test_reduced_exponential_fraction_retains_nonzero_floor(power):
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import exponential_floor_limit

    x = m.Symbol("x")
    r = m.Symbol("r", real=True)
    e = m.frac(m.E * x**power / r)
    proof = exponential_floor_limit(m, e, [x, m.S.One], {"dir": "+-"}, m.E / r)
    assert proof["counterexample"] == {"r": 2, "difference": "1"}
    assert (
        exponential_floor_limit(m, e, [x, m.S.One], {"dir": "+-"}, m.frac(m.E / r))
        is None
    )


def test_corpus_mutates_decimal_only_descriptor_without_rounding_or_relabeling():
    from just.fuzzing._fuzz_adversarial_corpus import variant

    c = {
        "kind": "expr",
        "op": "simplify",
        "arg": None,
        "desc": ["add", ["sym", "p"], ["float", "-1.23456789e-100", 60]],
    }
    result = variant(c, 877)
    assert result == variant(c, 877)
    assert result["mutation"] == "decimal-literal"
    assert result["desc"][:2] == c["desc"][:2]
    kind, text, prec = result["desc"][2]
    assert (kind, prec) == ("float", 60)
    assert text.startswith("-") and text.endswith("e-100")
    assert sum(a != b for a, b in zip(text, c["desc"][2][1])) == 1


def _acoth_zero_before_eager_reflection(m):
    x, y = m.symbols("x y")
    raw = ["fn", "acoth", ["sub", ["sym", "y"], ["sym", "x"]]]
    wrong = -m.acoth(x - y, evaluate=False)
    return [
        (raw, m.acoth(y - x, evaluate=False), {"kind": PROVEN}),
        (raw, wrong, {"kind": "refuted"}),
        (raw, wrong + 1, None),
    ]


def _acot_product_retains_the_prefactor(m):
    x, y, z = m.symbols("x y z")
    p = m.Symbol("p", positive=True)
    desc = [
        "mul",
        [
            "fn",
            "chebyshevt",
            ["int", 1],
            ["fn", "exp", ["mul", ["sym", "x"], ["const", "E"], ["sym", "x"]]],
        ],
        [
            "mul",
            ["fn", "acot", ["neg", ["sym", "y"]]],
            [
                "div",
                ["mul", ["rat", 3, 4], ["int", 100]],
                ["add", ["sym", "z"], ["sym", "p"]],
            ],
            ["fn", "gamma", ["fn", "exp", ["sym", "x"]]],
        ],
    ]
    factor = 75 * m.exp(m.E * x**2) * m.gamma(m.exp(x)) / (z + p)
    wrong = -factor * m.acot(y, evaluate=False)
    return [
        (desc, factor * m.acot(-y, evaluate=False), {"kind": PROVEN}),
        (desc, wrong, {"counterexample.difference": "-75*pi"}),
        (desc, wrong / 75, None),
    ]


def _acot_in_exponent_exact_tangent_witness(m):
    y, z = m.symbols("y z")
    desc = [
        "pow",
        ["float", "3.14159", None],
        [
            "mul",
            ["fn", "acot", ["neg", ["sym", "y"]]],
            ["fn", "tan", ["mul", ["rat", 5, 4], ["sym", "z"]]],
        ],
    ]
    base, tangent = m.Float("3.14159"), m.tan(5 * z / 4)
    return [
        (desc, base ** (tangent * m.acot(-y, evaluate=False)), {"kind": PROVEN}),
        (
            desc,
            base ** (-tangent * m.acot(y, evaluate=False)),
            {"counterexample.z": "1/5*pi"},
        ),
        (desc, base ** (tangent * m.acot(y, evaluate=False)), None),
    ]


def _acoth_elliptic_integral_never_uses_zero_exception(m):
    y = m.Symbol("y")
    k = m.elliptic_k(y)
    arg = ["fn", "elliptic_k", ["sym", "y"]]
    desc = ["fn", "acoth", ["neg", arg]]
    reflected = -m.acoth(k, evaluate=False)
    return [
        (desc, reflected, {"kind": PROVEN}),
        (desc, m.acoth(k, evaluate=False), None),
        (["fn", "acoth", ["neg", ["sub", arg, arg]]], reflected, None),
    ]


def _acot_reflection_witness_preserves_finite_denominator(m):
    from just.fuzzing._fuzz_gen import build

    arg = [
        "div",
        ["mul", ["neg", ["sym", "y"]], ["sym", "x"]],
        ["fn", "Abs", ["sym", "k"]],
    ]
    desc = ["fn", "acot", arg]
    a = build(arg, m)
    witness = {"x": 1, "y": 0, "k": 1, "difference": "-pi"}
    return [
        (desc, m.acot(a, evaluate=False), {"kind": PROVEN}),
        (desc, -m.acot(-a, evaluate=False), {"counterexample": witness}),
        (desc, m.acot(-a, evaluate=False), None),
    ]


@pytest.mark.parametrize(
    "build",
    [
        _acoth_zero_before_eager_reflection,
        _acot_product_retains_the_prefactor,
        _acot_in_exponent_exact_tangent_witness,
        _acoth_elliptic_integral_never_uses_zero_exception,
        _acot_reflection_witness_preserves_finite_denominator,
    ],
    ids=lambda build: build.__name__.lstrip("_"),
)
def test_acoth_oracle_checks_zero_before_eager_reflection(build):
    import sympy as m

    from just.fuzzing._fuzz_acoth_zero import check

    for desc, candidate, expected in build(m):
        _assert_proof(check(m, desc, candidate), expected)


def test_acoth_rational_argument_keeps_the_witness_away_from_the_pole():
    import sympy as m

    from just.fuzzing._fuzz_acoth_zero import check

    x, r = m.Symbol("x"), m.Symbol("r", real=True)
    for a in (-1, 0, 1):
        desc = [
            "fn",
            "acoth",
            [
                "div",
                ["mul", ["sym", "x"], ["int", -1]],
                ["add", ["rat", a, 2], ["sym", "r"]],
            ],
        ]
        arg = -x / (r + m.Rational(a, 2))
        assert (
            check(m, desc, m.acoth(arg, evaluate=False))["kind"]
            == "proven-by-exact-check"
        )
        proof = check(m, desc, -m.acoth(-arg, evaluate=False))
        assert proof["kind"] == "refuted"
        r0 = proof["counterexample"]["r"]
        assert r0 + m.Rational(a, 2) != 0


def test_laurent_piecewise_certificate_keeps_reachable_arms_and_poles():
    import sympy as m

    from just.fuzzing._fuzz_laurent_identity import check

    x, r = m.symbols("x r")
    o = m.Symbol("o", odd=True)

    def guarded(offset):
        condition = m.Ne(x + o, x + offset, evaluate=False)
        return m.Piecewise((1 / x, condition), (7, True), evaluate=False)

    inp = (m.Float("2.0") * x - 4) * guarded(m.Rational(7, 2)) / r
    out = (2 * x - 4) / (x * r)
    assert check(m, inp, out)["kind"] == "proven-by-exact-check"
    assert check(m, (2 * x - 4) * guarded(3) / r, out) is None
    assert check(m, (x - x**2) / x, 1 - x) is None


def test_atan_domain_requires_a_raw_directionless_input():
    from copy import deepcopy

    from just.fuzzing._fuzz_atan_domain import together_domain
    from just.fuzzing.hunt_adversarial import BACKENDS, classify

    desc = [
        "add",
        [
            "add",
            ["fn", "csch", ["const", "I"]],
            ["add", ["sub", ["int", 3], ["sym", "z"]], ["sym", "r"]],
        ],
        [
            "add",
            [
                "mul",
                ["fn", "atan", ["const", "zoo"]],
                ["sub", ["sym", "m"], ["int", 10]],
            ],
            ["sym", "r"],
            [
                "sub",
                ["sub", ["int", 12], ["float", "3.14159", 5]],
                ["pow", ["int", 10], ["sym", "y"]],
            ],
        ],
    ]
    proof = together_domain(desc)
    assert proof["parameters"]["m"] == 11
    outputs = {b: {"value": ["ok", b], "proof": proof} for b in BACKENDS}
    assert classify("together", outputs) == "outside-mathematical-domain"
    ordinary = deepcopy(desc)
    ordinary[2][1][1][2][1] = "oo"
    assert together_domain(ordinary) is None


def test_apart_infinity_certificate_checks_both_indeterminate_terms():
    import sympy as m

    from just.fuzzing._fuzz_apart_infinity import check

    x = m.Symbol("x")
    desc = [
        "mul",
        ["add", ["int", 2], ["sym", "x"]],
        ["add", ["sym", "x"], ["const", "oo"]],
    ]
    assert check(m, desc, (x + 2) * (x + m.oo))["kind"] == "proven-by-exact-check"
    proof = check(m, desc, x**2 + m.oo * x + m.oo)
    assert proof["counterexample"]["returned"] == "indeterminate"
    assert check(m, desc, m.oo + x ** m.Rational(1, 2)) is None


def test_public_apart_certificate_recognizes_only_the_factored_input():
    import sympy as m

    from just.fuzzing._fuzz_apart_infinity import check_affine_product

    x, y = m.symbols("x y")
    source = (x + 2) * (x + m.oo)
    expanded = x**2 + m.oo * x + m.oo
    assert check_affine_product(m, source, x, source)["kind"] == "proven-by-exact-check"
    assert check_affine_product(m, source, x, expanded)["kind"] == "refuted"
    assert check_affine_product(m, expanded, x, expanded) is None
    assert check_affine_product(m, source, y, expanded) is None


def test_symbolic_rref_requires_the_pivot_columns_and_row_space():
    import sympy as m

    from just.fuzzing._fuzz_symbolic_rref import check

    r, z = m.Symbol("r", real=True), m.Symbol("z")
    desc = [
        "matrix",
        3,
        3,
        [
            ["int", 1],
            ["div", ["sym", "r"], ["sym", "z"]],
            ["int", 5],
            ["int", 0],
            ["int", 0],
            ["int", 0],
            ["div", ["int", -1], ["int", 2]],
            ["int", 1],
            ["fn", "log", ["int", 1]],
        ],
    ]
    reduced = m.Matrix(
        [[1, 0, 10 * z / (2 * z + r)], [0, 1, 5 / (2 + r / z)], [0, 0, 0]]
    )
    assert check(m, desc, (reduced, (0, 1)))["kind"] == "proven-by-exact-check"
    assert check(m, desc, (reduced, (1, 2))) is None
    reduced[0, 2] += 1
    assert check(m, desc, (reduced, (0, 1))) is None


def test_spectral_domain_probe_requires_a_nonfinite_matrix_entry():
    from just.fuzzing._fuzz_spectral_domain import check

    x = ["sym", "x"]
    matrix = ["matrix", 2, 2, [["int", 1], x, ["int", 0], ["sub", ["const", "oo"], x]]]
    assert check(matrix)["entry"] == [1, 1]
    matrix[3][-1] = ["div", x, ["float", "-0.0", 60]]
    assert check(matrix)["reason"] == "division by literal zero"
    matrix[3][-1][-1][1] = "1e-20"
    assert check(matrix) is None
    matrix[3][-1] = ["div", x, x]
    assert check(matrix) is None
    matrix[3][-1] = ["div", ["const", "-oo"], ["float", "0.1", 5]]
    assert check(matrix)["entry"] == [1, 1]
    matrix[3][-1] = ["mul", ["const", "-oo"], ["sym", "o"]]
    assert check(matrix)["entry"] == [1, 1]
    matrix[3][-1] = ["mul", ["const", "-oo"], ["sym", "x"]]
    assert check(matrix) is None


def test_eigenvalue_certificate_rejects_only_proven_extra_zeros():
    import sympy as m

    from just.fuzzing._fuzz_dyadic_eigen import check

    x = m.Symbol("x")
    a = m.Matrix([[m.Float(4096, 5), 4095, 0], [4097, 4096, 0], [x, 0, 0]])
    assert check(m, a, {m.S.Zero: 2, m.Integer(8192): 1})["kind"] == "refuted"
    assert check(m, a, {x: 1, m.Integer(8192): 1}) is None
    d = m.sqrt(4096**2 - 1)
    assert (
        check(m, a, {m.S.Zero: 1, 4096 - d: 1, 4096 + d: 1})["kind"]
        == "proven-by-exact-check"
    )


def test_reversed_interval_membership_requires_a_real_order_contradiction():
    import sympy as m

    from just.fuzzing._fuzz_contains_order import check

    k, r = m.Symbol("k", integer=True), m.Symbol("r", real=True)
    point = ["sym", "k"]
    desc = [
        "setop",
        "Complement",
        [
            "setop",
            "Union",
            ["interval", ["int", 2], ["const", "-oo"], False, True],
            ["interval", ["int", 5], ["sym", "r"], False, False],
        ],
        [
            "setop",
            "SymmetricDifference",
            ["interval", ["int", -1], ["const", "oo"], True, False],
            ["interval", ["int", 2], ["rat", 1, 3], True, False],
        ],
    ]
    assert (
        check(m, desc, point, m.And(5 <= k, k <= -1, k <= r))["kind"]
        == "proven-by-exact-check"
    )
    assert check(m, desc, point, m.And(-5 <= k, k <= -1, k <= r)) is None
    assert check(m, desc, point, m.And(5 <= k, k <= -1, m.Ne(k, 0))) is None


def test_literal_free_corpus_mutation_renames_only_a_fresh_free_symbol():
    from just.fuzzing._fuzz_adversarial_corpus import variant

    desc = ["fn", "acoth", ["sub", ["sym", "y"], ["sym", "x"]]]
    case = {"kind": "expr", "op": "simplify", "arg": None, "desc": desc}
    result = variant(case, 883)
    assert result["mutation"] == "free-symbol-rename"
    assert result["desc"] == ["fn", "acoth", ["sub", ["sym", "z"], ["sym", "x"]]]
    assert desc[2][1] == ["sym", "y"]
    occupied = variant(dict(case, desc=["add", desc, ["sym", "z"]]), 883)
    assert occupied["mutation"] == "scalar-parameter-assumption"
    assert occupied["desc"] == ["add", desc, ["sym", "r"]]


def test_singular_lambert_uses_an_invertible_specialization():
    import sympy as m

    from just.fuzzing._fuzz_singular_lambert import check

    desc = [
        "matrix",
        2,
        2,
        [
            ["int", 1],
            ["fn", "LambertW", ["int", -1]],
            ["add", ["rat", 3, 4], ["sym", "x"]],
            ["int", 1],
        ],
    ]
    proof = check(m, desc, [m.nan, m.nan])
    assert proof["counterexample"] == {"x": "-3/4", "determinant": 1, "returned": "nan"}
    assert check(m, desc, [m.S.One, m.S.One]) is None
    desc[3][1][2][1] = 0
    assert check(m, desc, [m.nan, m.nan]) is None


@pytest.mark.parametrize("diagonal", [0, 1])
def test_singular_lambert_certificate_requires_both_gram_roots(diagonal):
    import sympy as m

    from just.fuzzing._fuzz_singular_lambert import check

    x = m.Symbol("x")
    w = m.LambertW(-1)
    trace = 1 + diagonal**2 + x * m.conjugate(x) + w * m.conjugate(w)
    disc = trace**2 - 4 * (diagonal - x * w) * (
        diagonal - m.conjugate(x) * m.conjugate(w)
    )
    hi, lo = (m.sqrt((trace + sign * m.sqrt(disc)) / 2) for sign in (1, -1))
    desc = [
        "matrix",
        2,
        2,
        [["int", diagonal], ["fn", "LambertW", ["int", -1]], ["sym", "x"], ["int", 1]],
    ]
    assert check(m, desc, [hi, lo])["kind"] == "proven-by-exact-check"
    assert check(m, desc, [hi, hi]) is None
    assert check(m, desc, [m.nan, m.nan])["kind"] == "refuted"


def test_radsimp_guard_requires_nonzero_dyadic_offset():
    import sympy as m

    from just.fuzzing._fuzz_radsimp_guard import check

    desc = [
        "add",
        ["add", ["sym", "y"], ["fn", "asec", ["const", "pi"]]],
        [
            "pw",
            ["add", ["int", 6], ["int", -7]],
            ["rel", "Ne", ["add", ["float", "-2.5", None], ["sym", "x"]], ["sym", "x"]],
            ["sub", ["sym", "k"], ["int", 4]],
        ],
        ["fn", "cos", ["fn", "Abs", ["sym", "p"]]],
    ]
    y, p = m.Symbol("y"), m.Symbol("p", positive=True)
    candidate = y + m.asec(m.pi) - 1 + m.cos(p)
    assert check(m, desc, candidate)["kind"] == "proven-by-exact-check"
    assert check(m, desc, candidate + 1) is None
    desc[2][2][2][1][1] = "-0.0"
    assert check(m, desc, candidate) is None


def test_complex_membership_probe_certifies_false_only_for_an_empty_difference():
    import sympy as m

    from just.fuzzing._fuzz_contains_order import check

    point = ["sym", "c"]
    desc = [
        "setop",
        "Complement",
        ["interval", ["int", 2], ["sym", "r"], True, True],
        ["interval", ["int", -1], ["sym", "r"], False, False],
    ]
    assert check(m, desc, point, m.false)["kind"] == "proven-by-exact-check"
    assert check(m, desc, point, m.true) is None
    desc[3][1][1] = 3
    assert check(m, desc, point, m.false) is None


@pytest.mark.parametrize(
    "numerator, returned, expected",
    [
        (-3, None, {"counterexample.expected": "I/2"}),
        (-1, None, {"counterexample.expected": "1/2"}),
        # At -1 the reflection does not preserve the half order.
        (
            -2,
            "power",
            {
                "kind": "refuted",
                "counterexample.expected": "0",
                "counterexample.returned": "I",
            },
        ),
    ],
    ids=["minus_three_halves", "minus_half", "minus_one"],
)
def test_chebyshev_branch_certificate_requires_the_observed_reflection(
    numerator, returned, expected
):
    import sympy as m

    from just.fuzzing._fuzz_chebyshev_branch import check

    y = m.Symbol("y")
    z = m.Rational(numerator, 2)
    desc = ["fn", "chebyshevt", ["sym", "y"], ["rat", numerator, 2]]
    correct = m.chebyshevt(y, z, evaluate=False)
    if returned == "power":
        reflected = (-m.S.One) ** y
    else:
        reflected = (-1) ** y * m.chebyshevt(y, -z, evaluate=False)
    assert check(m, desc, correct)["kind"] == PROVEN
    _assert_proof(check(m, desc, reflected), expected)
    if returned is None:
        assert check(m, desc, correct + 1) is None


def test_factor_inverse_cotangent_parity_certificates_require_the_right_shapes():
    import sympy as m

    from just.fuzzing._fuzz_acoth_zero import check
    from just.fuzzing._fuzz_gen import build

    arg = ["mul", ["sym", "r"], ["int", -2], ["sym", "y"]]
    a = build(arg, m)
    reflected = m.acot(-a, evaluate=False)
    assert (
        check(m, ["pow", ["fn", "acot", arg], ["int", 2]], reflected**2)["kind"]
        == "proven-by-exact-check"
    )
    assert check(m, ["pow", ["fn", "acot", arg], ["int", 3]], -(reflected**3)) is None

    root = [
        "fn",
        "root",
        ["pow", ["sym", "m"], ["int", -1]],
        ["pow", ["sym", "p"], ["int", -1]],
    ]
    for k in (1, 100):
        desc = ["fn", "acot", ["sub", root, ["int", k]]]
        a = build(["sym", "m"], m) ** -build(["sym", "p"], m) - k
        proof = check(m, desc, -m.acot(-a, evaluate=False))
        assert (proof is not None) == (k == 100)


def test_acot_reflection_with_negative_power_has_infinite_witness():
    import sympy as m

    from just.fuzzing._fuzz_acoth_zero import check

    x = m.Symbol("x")
    a = x ** m.Rational(-5, 6)
    desc = ["fn", "acot", ["neg", ["pow", ["sym", "x"], ["rat", -5, 6]]]]
    assert check(m, desc, m.acot(-a, evaluate=False))["kind"] == "proven-by-exact-check"
    reflected = -m.acot(a, evaluate=False)
    assert reflected.subs(x, m.oo) == -m.pi / 2
    assert check(m, desc, reflected)["counterexample"] == {
        "x": "oo",
        "difference": "-pi",
    }
    assert m.acot((-a).subs(x, m.oo)) == m.pi / 2


def test_document_mathematica_prefix_dispatch_and_operand_mutation():
    import sympy

    from just.fuzzing._fuzz_adversarial_corpus import variant
    from just.fuzzing._fuzz_table_run import outcome

    case = {
        "kind": "table",
        "op": "@parse_mathematica",
        "arg": None,
        "raw_reference": True,
        "desc": ["table", "parse_mathematica", 0, [["$s", "T", "--x"]], {}],
    }
    mutated = variant(case, 883)
    assert mutated["desc"][3][0][2] in ("--y", "--z")
    assert outcome(mutated, sympy) == ["err", "KeyError"]
    name = mutated["desc"][3][0][2][-1]
    mutated["desc"][3][0][2] = f"PreDecrement[{name}]"
    assert outcome(mutated, sympy) == [
        "ok",
        f"Function('PreDecrement')(Symbol('{name}'))",
    ]


def test_gruntz_symbolic_power_witness_checks_opposite_direction():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_corpus import variant
    from just.fuzzing._fuzz_adversarial_oracle import symbolic_power_limit_at_one

    source = "(x ** a - a ** x) / (x - a)"
    args = [["$s", "E", s] for s in (source, "x", "a")]
    case = {"kind": "table", "op": "@limit", "desc": ["table", "limit", 0, args, {}]}
    assert variant(case, 883)["desc"] == [
        "table",
        "limit",
        0,
        args,
        {"dir": ["$s", "T", "-"]},
    ]
    x, a = m.symbols("x a")
    expr = (x**a - a**x) / (x - a)
    wrong = m.oo * m.sign(m.exp(a * m.log(a)) - a**a)
    assert (
        symbolic_power_limit_at_one(m, expr, (x, a), {"dir": "-"}, wrong)["kind"]
        == "refuted"
    )
    assert (
        symbolic_power_limit_at_one(
            m, expr, (x, a), {"dir": "-"}, a**a * (1 - m.log(a))
        )["scope"]
        == "nonzero-center-symbolic-limit"
    )


@pytest.mark.parametrize("n", [0, 1])
def test_log_power_primitive_keeps_principal_logarithm(n):
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import log_power_primitive

    x = m.Symbol("x")
    lx, lp = m.log(x), m.log(x**x)
    integrand = x**n * lp
    if n == 0:
        good = x * lp - x**2 * lx / 2 - x**2 / 4
        bad = x**2 * lx / 2 - x**2 / 4
    else:
        good = x**2 * lp / 2 - x**3 * lx / 6 - x**3 / 9
        bad = x**3 * lx / 3 - x**3 / 9
    assert log_power_primitive(m, integrand, x, good)["kind"] == "proven-by-exact-check"
    proof = log_power_primitive(m, integrand, x, bad)
    assert proof["counterexample"] == {"x": "4*I", "difference": ["2*I*pi", "-8*pi"][n]}
    assert log_power_primitive(m, integrand, x, good + x) is None


def test_degenerate_exponential_primitive_with_shift_accepts_factored_exponential():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import degenerate_exp_primitive

    a, b, x = m.symbols("a b x")
    exp = m.exp(a + 1 + b * x)
    generic = ((b * x - 1) * exp / b**2, m.Ne(b**2, 0))
    correct = m.Piecewise(generic, (m.E * m.exp(a) * x**2 / 2, True))
    wrong = m.Piecewise(generic, (x**2 / 2, True))
    assert (
        degenerate_exp_primitive(m, x * exp, x, correct)["kind"]
        == "proven-by-exact-check"
    )
    assert (
        degenerate_exp_primitive(m, x * exp, x, wrong)["counterexample"][
            "expected_derivative"
        ]
        == "exp(2)"
    )


def test_max_document_seed_preserves_equation_and_refutes_unconditional_root():
    from pathlib import Path

    import sympy as m

    from just.fuzzing._fuzz_adversarial_corpus import variant
    from just.fuzzing._fuzz_adversarial_oracle import max_branch_root
    from just.fuzzing._fuzz_document_seeds import doc_cases

    seed = next(
        c
        for c in doc_cases(Path.cwd())
        if c["source"].endswith("solve-max-drops-the-active-branch-condition.md")
    )
    assert "Max(" in seed["desc"][3][0][2]
    assert variant(seed, 883)["mutation"] == "reciprocal-radical"
    x, y = m.symbols("x y")
    threshold = -m.Rational(5, 6)
    for weight in (m.sqrt(y), 1 / m.sqrt(y)):
        expr = weight + m.Max(threshold, x)
        proof = max_branch_root(m, expr, x, [-weight])
        assert proof["counterexample"] == {
            "parameter": 1,
            "root": -1,
            "residual": "1/6",
        }
        guarded = m.Piecewise((-weight, weight < -threshold), (m.nan, True))
        assert (
            max_branch_root(m, expr, x, [guarded])["obligation"]
            == "max-solve-omits-plateau"
        )


@pytest.mark.parametrize("sign", ["", "-"])
def test_density_document_mutation_changes_amplitudes_without_changing_trace(sign):
    import sympy as m

    from just.fuzzing._fuzz_adversarial_corpus import variant

    matrix = f"[[1/2,{sign}1/2],[{sign}1/2,1/2]]"
    case = {
        "kind": "table",
        "op": "@matrix_to_density",
        "desc": ["table", "matrix_to_density", 0, [["$s", "M", matrix]], {}],
    }
    mutated = variant(case, 883)
    assert mutated["mutation"] == "unequal-state-amplitudes"
    rho = m.Matrix(m.sympify(mutated["desc"][3][0][2]))
    assert rho == rho.H == rho * rho
    assert rho.trace() == 1
    assert rho[0, 1] == m.Rational(f"{sign}12/25")


def test_mechanics_mutation_keeps_python_integer_replacements():
    from just.fuzzing._fuzz_adversarial_corpus import variant
    from just.fuzzing._fuzz_table import decode_case

    case = {
        "kind": "table",
        "op": "@msubs",
        "desc": [
            "table",
            "msubs",
            8,
            [["$s", "E", "x/y"], ["$ref", [1]]],
            {"smart": True},
        ],
    }
    mutated = variant(case, 883)
    assert mutated["mutation"] == "integer-substitution"
    _, args, kw = decode_case(mutated["desc"])
    assert list(args[1].values()) == [7, 4]
    assert all(type(value) is int for value in args[1].values())
    assert kw == {"smart": True}


def test_mixed_partial_certificate_requires_the_observed_argument_leak():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import compound_mixed_partial

    x, z = m.symbols("x z", positive=True)
    u, v = m.symbols("u v")
    h = m.Function("h")
    expr = h(m.sqrt(z), m.sqrt(x))
    d = m.Derivative(h(u, v), u, v, evaluate=False)
    scale = 1 / (4 * m.sqrt(x) * m.sqrt(z))
    correct = scale * m.Subs(d, (u, v), (m.sqrt(z), m.sqrt(x)))
    leaked = scale * m.Subs(d, u, m.sqrt(z))
    assert (
        compound_mixed_partial(m, expr, (z, x), correct)["kind"]
        == "proven-by-exact-check"
    )
    assert compound_mixed_partial(m, expr, (z, x), leaked)["kind"] == "refuted"
    assert compound_mixed_partial(m, expr, (z, x), correct + v) is None


def test_acoth_derivative_certificate_accepts_either_squared_sign():
    import sympy as m

    from just.fuzzing._fuzz_acoth_zero import check_derivative
    from just.fuzzing.hunt_adversarial import classify

    x, y = m.symbols("x y")
    p = m.Symbol("p", positive=True)
    a = -p / 2 - m.cos(x) / y
    desc = [
        "fn",
        "acoth",
        [
            "add",
            ["div", ["fn", "cos", ["sym", "x"]], ["neg", ["sym", "y"]]],
            [
                "add",
                ["mul", ["sym", "p"], ["rat", -1, 2]],
                ["sub", ["sym", "x"], ["sym", "x"]],
            ],
        ],
    ]
    outcomes = {}
    for name, z in (("native", a), ("reference", -a)):
        result = m.sin(x) / y / (1 - z**2)
        proof = check_derivative(m, desc, "x", result)
        assert proof["kind"] == "proven-by-exact-check"
        assert check_derivative(m, desc, "y", result) is None
        outcomes[name] = {"proof": proof, "value": ["ok", m.srepr(result)]}
    outcomes["dialect"] = outcomes["native"]
    assert classify("diff", outcomes) == "proved-equivalent"


def test_constant_acot_primitive_refutes_reflection_before_evaluation():
    import sympy as m

    from just.fuzzing._fuzz_acoth_zero import check_primitive

    x, z = m.symbols("x z")
    k = m.Symbol("k", integer=True)
    desc = ["fn", "acot", ["add", ["div", ["sym", "k"], ["const", "I"]], ["sym", "z"]]]
    a = z - m.I * k
    assert (
        check_primitive(m, desc, x * m.acot(a, evaluate=False))["kind"]
        == "proven-by-exact-check"
    )
    assert check_primitive(m, desc, -x * m.acot(-a, evaluate=False))[
        "counterexample"
    ] == {
        "k": 0,
        "z": 0,
        "derivative_difference": "-pi",
    }
    assert check_primitive(m, desc, -x * m.acot(a, evaluate=False)) is None


def test_scaled_sinc_matches_requested_germ_not_output_format():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import scaled_sinc_germ

    x = m.Symbol("x")
    e = m.sinc(100 * x)
    exact = m.sin(100 * x) / (100 * x)
    jet = 1 - 100**2 * x**2 / 6 + 100**4 * x**4 / 120 + m.Order(x**6, x)
    outcomes = {}
    for name, value in (("native", jet), ("dialect", jet), ("reference", exact)):
        proof = scaled_sinc_germ(m, e, x, 0, 6, value)
        assert proof["kind"] == "proven-by-exact-check"
        outcomes[name] = {"value": ["ok", m.srepr(value)], "proof": proof}
    assert classify("series", outcomes) == "proved-equivalent"
    assert scaled_sinc_germ(m, e, x, 0, 6, jet + x**2) is None
    assert scaled_sinc_germ(m, e, x, 0, 4, jet) is None
    outcomes["reference"]["proof"].pop("scope")
    assert classify("series", outcomes) == "unresolved-value-or-form"


@pytest.mark.parametrize("cut", [-1, 0])
@pytest.mark.parametrize("backend", ["sympy_bela", "sympy"])
def test_laurent_ode_witness_avoids_the_pole(cut, backend):
    from importlib import import_module

    from just.fuzzing._fuzz_interval_proofs import laurent_forcing_primitive

    m = import_module("sympy_bela.sympy" if backend == "sympy_bela" else backend)

    x = m.Symbol("x")
    tail = x**4 / 4 + x**2 / 2
    forcing = m.Piecewise((1 / x + 5 * x, x < cut), (x**3 + x, True))
    verdict = laurent_forcing_primitive(m, forcing, x, tail)
    assert verdict["kind"] == "refuted"
    assert verdict["counterexample"] == {
        "at": -2,
        "expected": "-21/2",
        "returned": "-10",
    }
    continuous = m.Piecewise(
        (m.log(x) + 5 * x**2 / 2, x < cut),
        (tail + m.Rational(7, 4) + m.I * m.pi, True),
    )
    verdict = laurent_forcing_primitive(m, forcing, x, continuous)
    if cut == -1:
        assert verdict["kind"] == "proven-by-exact-check"
    else:
        assert verdict is None


def test_parallel_min_roots_requires_parallel_branches_and_feasible_parameters():
    import sympy as m

    from just.fuzzing._fuzz_elementary_solve import parallel_min_roots

    x, y, z = m.symbols("x y z")
    for shift, params, root in (
        (0, {y: -1}, 1),
        (1, {y: -1}, 0),
        (m.tan(z), {y: -1, z: 0}, 1),
    ):
        expr = m.Min(x + y, x) + shift
        verdict = parallel_min_roots(m, expr, x, [])
        assert verdict["kind"] == "refuted"
        assert verdict["counterexample"]["root"] == str(root)
        assert expr.subs({**params, x: root}, simultaneous=True) == 0
        assert parallel_min_roots(m, expr, x, [root]) is None
    y = m.Symbol("y", positive=True)
    assert parallel_min_roots(m, m.Min(x + y, x, evaluate=False), x, []) is None
    assert parallel_min_roots(m, m.Min(x + z, 2 * x), x, []) is None


@pytest.mark.parametrize("backend", ["sympy_bela", "sympy"])
def test_singular_elementary_product_roots_exclude_zero(backend):
    from importlib import import_module

    from just.fuzzing._fuzz_elementary_solve import singular_product_roots

    m = import_module("sympy_bela.sympy" if backend == "sympy_bela" else backend)
    x = m.Symbol("x")
    p = m.Symbol("p", positive=True)
    for expr, roots in (
        (x * m.log(x), [m.S.One]),
        (x * x**m.I, []),
        (x * x ** (-m.I), []),
        ((x * m.log(m.sqrt(x)) / p**2) ** 4, [m.S.One]),
    ):
        assert (
            singular_product_roots(m, expr, x, roots)["kind"] == "proven-by-exact-check"
        )
        assert singular_product_roots(m, expr, x, [0, *roots])["kind"] == "refuted"
    assert singular_product_roots(m, x * m.log(x + 1), x, [0]) is None


def test_parallel_min_certificate_checks_both_including_the_seam():
    import sympy as m

    from just.fuzzing._fuzz_elementary_solve import parallel_min_roots

    x, y = m.symbols("x y")
    expr = m.Min(x + y, x) + 2
    left = m.Piecewise((-2 - y, y < 0), (m.nan, True))
    right = m.Piecewise((-2, y >= 0), (m.nan, True))
    seam_hole = m.Piecewise((-2, y > 0), (m.nan, True))
    assert (
        parallel_min_roots(m, expr, x, [right, left])["kind"] == "proven-by-exact-check"
    )
    assert parallel_min_roots(m, expr, x, [left, seam_hole]) is None
    assert parallel_min_roots(m, expr, x, [left]) is None


@pytest.mark.parametrize("degree", [12, 13])
def test_cyclotomic_binomial_checks_equivalence_and_completeness(degree):
    import sympy as m

    from just.fuzzing._fuzz_cyclotomic_roots import positive_scale_binomial

    x = m.Symbol("x")
    p = m.Symbol("p", positive=True)
    exponent = m.Rational(1, degree)
    radius = m.pi**exponent * p ** (-exponent)
    expr = x**degree + m.pi / p
    roots = [radius * (-1) ** m.Rational(2 * k + 1, degree) for k in range(degree)]
    polar = radius * (m.cos(m.pi * exponent) + m.I * m.sin(m.pi * exponent))
    assert (
        positive_scale_binomial(m, expr, x, [polar, *roots[1:]])["kind"]
        == "proven-by-exact-check"
    )
    assert (
        positive_scale_binomial(m, expr, x, roots[1:])["obligation"]
        == "missing-cyclotomic-binomial-root"
    )
    assert (
        positive_scale_binomial(m, expr, x, [2 * roots[0], *roots[1:]])["obligation"]
        == "invalid-cyclotomic-binomial-root"
    )
    assert positive_scale_binomial(m, expr, x, [m.Float(1), *roots[1:]]) is None


def test_symbolic_evalf_certificate_checks_the_zero_value():
    import sympy as m

    from just.fuzzing._fuzz_acoth_zero import check_approximation

    r = m.Symbol("r", real=True)
    desc = [
        "fn",
        "acoth",
        [
            "fn",
            "tan",
            ["mul", ["neg", ["float", "0.5", None]], ["mul", ["int", 3], ["sym", "r"]]],
        ],
    ]
    t = m.tan(m.Float("1.5") * r)
    assert (
        check_approximation(m, desc, m.acoth(-t, evaluate=False))["kind"]
        == "proven-by-exact-check"
    )
    assert check_approximation(m, desc, -m.acoth(t))["counterexample"] == {
        "r": 0,
        "difference": "-I*pi",
    }
    assert check_approximation(m, desc, m.acoth(m.tan(r))) is None


@pytest.mark.parametrize("backend", ["sympy_bela", "sympy"])
def test_rational_exponential_infinity_tracks_the_sign_of_the_affine_exponent(backend):
    from importlib import import_module

    from just.fuzzing._fuzz_adversarial_oracle import rational_base_limit_at_infinity

    m = import_module("sympy_bela.sympy" if backend == "sympy_bela" else backend)
    x = m.Symbol("x")
    expr = m.Rational(2, 3) ** (1 - 3 * x)
    check = rational_base_limit_at_infinity
    assert check(m, expr, [x, m.oo], {}, m.oo)["kind"] == "proven-by-exact-check"
    assert check(m, expr, [x, -m.oo], {}, m.S.Zero)["kind"] == "proven-by-exact-check"
    assert check(m, expr, [x, -m.oo], {}, m.oo)["kind"] == "refuted"
    assert check(m, expr, [x, m.S.Zero], {}, m.oo) is None


def test_expand_cotangent_ceiling_checks_sign_at_regular_zero():
    import sympy as m

    from just.fuzzing._fuzz_acoth_zero import check_expand

    r, z = m.Symbol("r", real=True), m.Symbol("z")
    desc = [
        "fn",
        "ceiling",
        [
            "fn",
            "acot",
            [
                "div",
                ["sub", ["const", "pi"], ["sym", "r"]],
                ["add", ["sym", "r"], ["sym", "z"], ["sym", "r"]],
            ],
        ],
    ]
    argument = m.pi / (2 * r + z) - r / (2 * r + z)
    correct = m.ceiling(m.acot(argument, evaluate=False))
    reflected = m.ceiling(-m.acot(-argument, evaluate=False))
    assert check_expand(m, desc, correct)["kind"] == "proven-by-exact-check"
    verdict = check_expand(m, desc, reflected)
    assert verdict["counterexample"] == {
        "r": "pi",
        "z": 0,
        "expected": 2,
        "returned": -1,
    }
    assert check_expand(m, desc, m.S.Zero) is None


def test_reciprocal_acoth_complete_set_excludes_an_unreachable_pole():
    import sympy as m

    from just.fuzzing._fuzz_elementary_solve import reciprocal_acoth_roots

    x, z = m.symbols("x z")
    c = m.acoth(m.Rational(2, 3))
    expr = -m.Rational(1, 3) / (x + z) - c**3
    root = m.FiniteSet(-z - 1 / (3 * c**3))
    complement = m.Complement(root, m.FiniteSet(-z), evaluate=False)
    for candidate in (root, complement):
        assert (
            reciprocal_acoth_roots(m, expr, x, {}, candidate)["scope"]
            == "complete-solution-set"
        )
    assert reciprocal_acoth_roots(m, expr, x, {}, m.FiniteSet(-z)) is None
    assert reciprocal_acoth_roots(m, expr, x, {"domain": m.S.Reals}, root) is None


def test_dyadic_affine_log_primitive_compares_stored_coefficients():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import dyadic_affine_log_primitive

    x, y, z = m.symbols("x y z")
    affine = x + z + m.Rational(7, 3)
    c = m.Float("8.3", 30)
    expr = x**3 + 10 + c * y + m.Rational(1, 4) / affine
    primitive = (
        m.Float("0.25") * x**4 + x * (10 + c * y) + m.log(12 * x + 12 * z + 28) / 4
    )
    assert (
        dyadic_affine_log_primitive(m, expr, x, primitive)["kind"]
        == "proven-by-exact-check"
    )
    assert dyadic_affine_log_primitive(m, expr, x, primitive + x) is None


def test_risch_float_power_rejects_captured_dyadic_euler_gamma():
    import sympy as m

    from just.fuzzing._fuzz_risch_float_power import check

    x = m.Symbol("x")
    a = m.Symbol("m", integer=True, nonnegative=True)
    n = m.Symbol("n", negative=True)
    r = m.Symbol("r", real=True)
    scale = a ** m.Float(-0.20264270961447964) / (2 * n)
    expr = m.sin(10 * r**100 * x) + scale * (m.I + m.EulerGamma / x)
    # The historical result's real coefficient after m=1, n=-1,
    # r=0 is the negative of this stored dyadic divided by two.
    rounded = m.Float(0.5772156649015329)
    candidate = scale * (m.I * x + rounded * m.log(x))
    assert check(m, expr, x, candidate)["kind"] == "refuted"


def test_inert_set_checker_treats_nan_as_a_literal_noncomplex_atom():
    import sympy as m

    from just.fuzzing._fuzz_set_partition import raw_check

    atom = ["const", "nan"]
    left = ["finiteset", atom, ["int", 1]]
    complex_plane = ["sconst", "Complexes"]
    assert (
        raw_check(m, "set_complement", left, complex_plane, m.FiniteSet(m.nan))["kind"]
        == "proven-by-exact-check"
    )
    wrong = raw_check(m, "set_complement", left, complex_plane, m.S.EmptySet)
    assert wrong["counterexample"]["point"] == "nan"
    assert (
        raw_check(
            m,
            "set_union",
            ["interval", atom, ["int", 1], False, False],
            complex_plane,
            m.S.Complexes,
        )["kind"]
        == "unknown"
    )


def test_scaled_inequality_checker_includes_infinity_only_when_admitted():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import reference_check

    x = m.Symbol("x", extended_real=True)
    original = m.Le(3 * x, x)
    bad = reference_check(m, [("python", "simplify", [original], {}, m.Le(x, 0))])
    assert bad["kind"] == "refuted"
    assert "'x': 'oo'" in bad["counterexample"]
    good = reference_check(m, [("python", "simplify", [original], {}, original)])
    assert good["kind"] == "proven-by-exact-check"

    x = m.Symbol("x", real=True)
    finite = reference_check(
        m, [("python", "simplify", [m.Le(3 * x, x)], {}, m.Le(x, 0))]
    )
    assert finite["kind"] != "refuted"


def test_collected_piecewise_checker_preserves_complex_infinity_fallback():
    import json

    import sympy as m

    from just.fuzzing._fuzz_gen import build
    from just.fuzzing._fuzz_raw_boolean import check_collected_piecewise

    fixture = ROOT / "tests/py/fuzz/collect_complex_infinity_piecewise.json"
    desc = json.loads(fixture.read_text())["desc"]
    k, r, y, n = [build(["sym", name], m) for name in ("k", "r", "y", "n")]
    first, factor = k**-2 * r**-2, m.cos(y**n)
    held = m.Ne(y, y + m.I, evaluate=False)
    correct = factor * m.Piecewise((first, held), (m.exp(-4), True), evaluate=False)
    assert (
        check_collected_piecewise(m, desc, correct)["kind"] == "proven-by-exact-check"
    )
    verdict = check_collected_piecewise(m, desc, factor * first)
    assert verdict["kind"] == "refuted"
    assert verdict["counterexample"]["y"] == "zoo"
    assert check_collected_piecewise(m, desc, factor) is None


def test_infinite_affine_checker_rejects_domain_loss():
    import json

    import sympy as m

    from just.fuzzing._fuzz_raw_boolean import infinity_equivalence

    path = ROOT / "tests/py/fuzz/simplify_infinite_affine_terms.json"
    desc = json.loads(path.read_text())["desc"]
    x, y = m.symbols("x y")
    assert (
        infinity_equivalence(m, desc, 25.0 * y <= -x + m.oo)["kind"]
        == "proven-by-exact-check"
    )
    bad = infinity_equivalence(m, desc, 1.0 * x + 25.0 * y <= m.oo)
    assert bad["kind"] == "refuted"
    assert bad["counterexample"]["returned"] == "undefined"
    assert infinity_equivalence(m, desc, 25.0 * y <= x + m.oo) is None


def test_boolean_substitution_requires_complete_proofs_for_equivalence():
    exact = {"kind": "proven-by-exact-check", "scope": "complete-boolean-relation"}
    results = {
        "native": {"value": ["ok", "Eq(x, 1)"], "proof": exact},
        "dialect": {"value": ["ok", "Eq(x, 1)"], "proof": exact},
        "reference": {"value": ["ok", "Eq(1, x)"], "proof": exact},
    }
    assert classify("subs", results) == "proved-equivalent"
    results["reference"]["proof"] = {"kind": "proven-by-exact-check"}
    assert classify("subs", results) == "unresolved-value-or-form"


def test_fractional_floor_certificate_scales_the_omitted_term():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import exponential_floor_limit

    x = m.Symbol("x")
    k, r = m.Symbol("k", integer=True), m.Symbol("r", real=True)
    e = 24 * m.frac(m.E * x**2 / r) / (k**x * r)
    result = 24 * m.E / (k * r**2)
    proof = exponential_floor_limit(m, e, [x, m.S.One], {"dir": "+-"}, result)
    assert proof["kind"] == "refuted"
    assert proof["counterexample"]["difference"] == "12"
    assert exponential_floor_limit(m, e, [x, m.S.One], {}, 2 * result) is None
    point_value = 24 * m.frac(m.E / r) / (k * r)
    assert exponential_floor_limit(m, e, [x, m.S.One], {}, point_value) is None
    proof = exponential_floor_limit(m, e, [x, m.S.One], {"dir": "+-"}, point_value)
    assert proof["counterexample"] == {
        "k": 1,
        "r": "E",
        "expected": "nonexistent",
        "returned": "0",
    }


def test_modular_acos_germ_certificate_checks_exact_constant():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import modular_acos_limit_at_one

    x, y = m.symbols("x y")
    k = m.Symbol("k", integer=True)
    expr = m.acos(m.Mod(-m.S.Half, x)) / (k**x * (y - 7))
    kw = {"dir": "+-"}
    expected = m.pi / (3 * k * (y - 7))
    assert (
        modular_acos_limit_at_one(m, expr, [x, m.S.One], kw, expected)["scope"]
        == "requested-limit-germ"
    )
    assert modular_acos_limit_at_one(m, expr, [x, m.S.One], kw, 2 * expected) is None
    assert modular_acos_limit_at_one(m, expr, [x, m.S(2)], kw, expected) is None


def test_falling_factorial_limit_certificate_needs_real_order_germ():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import (
        oscillatory_falling_factorial_limit,
    )

    x = m.Symbol("x")
    p = m.Symbol("p", positive=True)
    r = m.Symbol("r", real=True)
    n = m.Symbol("n", negative=True)
    expr = p ** m.sinc(m.ff(10, x) + x + n + r**-2)
    kwargs = {"dir": "+"}
    verdict = oscillatory_falling_factorial_limit(m, expr, [x, m.oo], kwargs, m.S.One)
    assert verdict["counterexample"]["cluster_values"] == [1, 2]
    for at in (m.S.One, -m.oo):
        assert (
            oscillatory_falling_factorial_limit(m, expr, [x, at], kwargs, m.S.One)
            is None
        )


def test_closed_set_substitution_certificate_rejects_a_symbolic_endpoint():
    import sympy as m

    from just.fuzzing._fuzz_set_partition import closed_substitution

    literal = ["interval", ["int", 0], ["int", 2], False, True]
    result = m.Interval.Ropen(0, 2)
    assert closed_substitution(m, literal, result)["kind"] == "proven-by-exact-check"
    assert closed_substitution(m, literal, m.Interval(0, 2))["kind"] == "refuted"
    symbolic = ["interval", ["int", 0], ["sym", "x"], False, True]
    assert closed_substitution(m, symbolic, result)["kind"] == "unknown"


def test_every_bug_page_has_a_reproducible_mutable_seed():
    from collections import defaultdict

    from just.fuzzing._fuzz_adversarial_corpus import variant
    from just.fuzzing._fuzz_document_seeds import doc_cases

    cases = defaultdict(list)
    for row in doc_cases(ROOT):
        cases[row["source"].split(":", 1)[0].split("#", 1)[0]].append(row)
    indexes = {"checked-and-not-bugs.md", "upstream-report-candidates.md"}
    pages = {
        p.relative_to(ROOT).as_posix()
        for p in (ROOT / "docs/known-differences").glob("*.md")
        if p.name not in indexes
    }
    assert not pages.difference(cases)
    assert not {p for p in pages if not any(variant(row, 883) for row in cases[p])}


def test_reciprocal_square_root_solver_proof_requires_both_principal_roots():
    import sympy as m

    from just.fuzzing._fuzz_elementary_solve import reciprocal_square_root_roots

    x = m.Symbol("x")
    p = m.Symbol("p", positive=True)
    expr = (5 * p * x + 1 / m.sqrt(x)) / 7
    r = (5 * p) ** (-m.S.One / 3)
    hi = (r * (1 + m.I * m.sqrt(3)) / 2).expand() ** 2
    lo = (r * (1 - m.I * m.sqrt(3)) / 2).expand() ** 2
    check = reciprocal_square_root_roots
    assert check(m, expr, x, [hi, lo])["kind"] == "proven-by-exact-check"
    assert check(m, expr, x, [hi, hi]) is None
    assert check(m, expr, x, [r**2, lo]) is None
    assert check(m, expr + 1, x, [hi, lo]) is None


def test_reciprocal_sinc_germ_accepts_expanded_denominator_not_wrong_coefficient():
    import sympy as m

    from just.fuzzing._fuzz_series_legacy import _reciprocal_sinc_germ

    x, z, p = m.symbols("x z p")
    center = 10 + p
    tail = m.Order(x**3, x)
    constant = 3 * z / center
    assert _reciprocal_sinc_germ(
        m, x, 3 * z, center, constant - 5 * z * x**2 / center**2 + tail
    )
    assert _reciprocal_sinc_germ(
        m, x, 3 * z, center, constant - 15 * z * x**2 / m.expand(3 * center**2) + tail
    )
    assert (
        _reciprocal_sinc_germ(
            m, x, 3 * z, center, constant - 5 * z * x**2 / (3 * center**2) + tail
        )
        is None
    )


def test_infinite_implication_checks_the_finite_threshold():
    import sympy as m

    from just.fuzzing._fuzz_raw_boolean import infinity_equivalence

    desc = [
        "bool",
        "And",
        [
            "bool",
            "Implies",
            ["rel", "Lt", ["neg", ["sym", "r"]], ["pow", ["rat", 7, 3], ["int", 6]]],
            ["rel", "Le", ["add", ["const", "oo"], ["sym", "x"]], ["sym", "r"]],
        ],
        ["sym", "z"],
    ]
    x, z = m.symbols("x z")
    r = m.Symbol("r", real=True)
    cutoff = m.Le(r, -(m.Rational(7, 3) ** 6))
    assert (
        infinity_equivalence(m, desc, m.And(z, cutoff))["scope"]
        == "complete-boolean-relation"
    )
    assert (
        infinity_equivalence(
            m, desc, m.And(z, m.Or(cutoff, m.Ge(x, m.oo, evaluate=False)))
        )
        is None
    )
    assert (
        infinity_equivalence(m, desc, m.And(z, m.Lt(r, -(m.Rational(7, 3) ** 6))))
        is None
    )


def test_nonfinite_tangent_product_does_not_supply_finite_roots():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import nonfinite_product_roots

    x = m.Symbol("x")
    r = m.Symbol("r", real=True)
    scale = r * m.sin(m.Rational(1, 3))
    expr = scale * (m.zoo - m.Float(2) * x) * m.tan(x) ** 2
    assert nonfinite_product_roots(m, expr, x, [])["kind"] == "proven-by-exact-check"
    assert nonfinite_product_roots(m, expr, x, [0, m.zoo])["kind"] == "refuted"
    assert (
        nonfinite_product_roots(m, scale * (1 - 2 * x) * m.tan(x) ** 2, x, [0]) is None
    )


def _logarithmic_reciprocal_log(m, x):
    z = m.Symbol("z")
    r = m.Symbol("r", real=True)
    expr = x * z * m.exp(r) / ((x + m.S.Half) * m.log(x))
    omitted = "reciprocal-log-omits-zero-scale-fiber"
    return [
        (expr, [0], {"counterexample": {"at": 0, "parameters": {"r": 0, "z": 1}}}),
        (expr, [], {"obligation": omitted}),
        (x * z * m.exp(r) / (x + m.S.Half), [0], None),
    ]


def _logarithmic_zero_base_continuum(m, x):
    expression = (x - m.I) * m.Pow(0, x)
    return [
        (expression, [], {"counterexample": {"missing": 1}}),
        (expression, [m.I], {"counterexample": {"root": "I"}}),
        ((x - m.I) * 2**x, [m.I], None),
    ]


@pytest.mark.parametrize(
    "build",
    [_logarithmic_reciprocal_log, _logarithmic_zero_base_continuum],
    ids=lambda build: build.__name__.removeprefix("_logarithmic_"),
)
def test_logarithmic_checker_separates_invalid_and_missing_roots(build):
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import logarithmic_zero_candidate

    x = m.Symbol("x")
    for expr, roots, expected in build(m, x):
        _assert_proof(logarithmic_zero_candidate(m, expr, x, roots), expected)


def test_latex_atan_domain_excludes_only_the_zero_divisor_shape():
    from just.fuzzing._fuzz_atan_domain import parse_domain

    divisor = ["int", 0]
    expr = ["add", ["rat", 1, 2], ["fn", "atan", ["div", ["int", 12], divisor]]]
    assert parse_domain(["ptext", "latex", expr])["kind"] == "outside-domain"
    assert parse_domain(["ptext", "noeval", expr]) is None
    divisor[1] = 1
    assert parse_domain(["ptext", "latex", expr]) is None


def test_closed_noeval_parser_renderings_preserve_the_sign():
    from just.fuzzing._fuzz_parse_rendering import check

    desc = [
        "ptext",
        "noeval",
        [
            "mul",
            [
                "sub",
                ["pow", ["float", "0.5", None], ["int", 2]],
                ["neg", ["rat", 2, 3]],
            ],
            ["const", "pi"],
        ],
    ]
    assert check(desc, "pi*(0.5**2 - (-2)/3)")["scope"] == "closed-parser-rendering"
    assert check(desc, "pi*(0.5**2 - (-1)*2/3)")["scope"] == "closed-parser-rendering"
    assert check(desc, "pi*(0.5**2 - 2/3)") is None


def test_affine_equality_args_checks_original_operands_at_infinity():
    import sympy as m

    from just.fuzzing._fuzz_raw_boolean import affine_equality_args

    x = m.Symbol("x")
    desc = ["rel", "Eq", ["add", ["int", 2], ["sym", "x"]], ["sym", "x"]]
    held = ["Equality", [m.srepr(x + 2), m.srepr(x)]]
    assert affine_equality_args(m, desc, held)["kind"] == "proven-by-exact-check"
    assert (
        affine_equality_args(m, desc, ["BooleanFalse", []])["counterexample"]["x"]
        == "oo"
    )
    assert (
        affine_equality_args(m, desc, ["Equality", [m.srepr(x + 1), m.srepr(x)]])
        is None
    )
    desc[3] = ["sym", "r"]
    assert affine_equality_args(m, desc, ["BooleanFalse", []]) is None


def test_affine_free_symbols_distinguishes_constructor_loss_from_symbol_collection():
    import sympy as m

    from just.fuzzing._fuzz_raw_boolean import affine_free_symbols

    y = m.Symbol("y")
    p = m.Symbol("p", positive=True)
    desc = [
        "rel",
        "Eq",
        ["add", ["sym", "p"], ["sym", "y"]],
        ["sub", ["sym", "y"], ["int", 2]],
    ]
    held = m.Eq(p + y, y - 2, evaluate=False)
    assert affine_free_symbols(m, desc, held, {p, y})["kind"] == "proven-by-exact-check"
    assert affine_free_symbols(m, desc, m.false, set())["counterexample"]["y"] == "oo"
    assert affine_free_symbols(m, desc, held, set()) is None


def test_ordered_infinity_comparison_preserves_defined_truth():
    import sympy as m

    from just.fuzzing._fuzz_raw_boolean import infinity_equivalence

    x = m.Symbol("x")
    q = m.Symbol("q", rational=True)
    desc = [
        "rel",
        "Le",
        ["pow", ["sym", "q"], ["int", 2]],
        ["add", ["sym", "x"], ["sym", "k"], ["const", "oo"]],
    ]
    assert infinity_equivalence(m, desc, m.Le(q**2, x + m.oo))
    assert infinity_equivalence(m, desc, m.Ge(x, -m.oo, evaluate=False))
    assert infinity_equivalence(m, desc, m.Ge(x, m.oo, evaluate=False)) is None
    assert infinity_equivalence(m, desc, m.false) is None


@pytest.mark.parametrize("speed", [2, -3, 2**64 + 1])
def test_laurent_constant_speed_scales_each_pole_order(speed):
    import sympy as m
    from sympy.integrals.risch import DifferentialExtension

    from just.fuzzing._fuzz_adversarial_oracle import laurent_double_poles

    x, t = m.symbols("x t")
    tower = DifferentialExtension(extension={"D": [m.Poly(1, x), m.Poly(speed, t)]})
    f = t**2 - 1
    p = m.Poly(
        -3 * (t - 1) ** 2 - 9 * (t + 1) ** 2 - 4 * speed * (t + 1) * (t - 1) ** 2, t
    )
    q = m.Poly(speed**2 * f**2, t)
    h0 = m.Poly((-3 * t - 6) / speed**2, t)
    h1 = m.Poly((2 * t - 2) / speed, t)
    args = (m, m.Poly(36, t), m.Poly((t - 2) * f**2, t), m.Poly(f, t), 2, tower)
    assert (
        laurent_double_poles(*args, (p, q, [h0, h1]))["kind"] == "proven-by-exact-check"
    )
    assert (
        laurent_double_poles(*args, (p, q, [h0, -h1]))["obligation"]
        == "laurent-jet-evaluation"
    )


def test_covariant_rendering_ignores_only_default_symbol_commutativity():
    from just.fuzzing.hunt_adversarial import classify

    op = "@CovarDerivativeOp.__call__"

    def classify_pair(native, reference):
        return classify(
            op,
            {
                "native": {"value": ["ok", native], "proof": None},
                "dialect": {"value": ["ok", native], "proof": None},
                "reference": {"value": ["ok", reference], "proof": None},
            },
        )

    assert (
        classify_pair("F(Symbol('x'))", "F(Symbol('x', commutative=True))")
        == "rendering-disagreement"
    )
    assert (
        classify_pair("F(Symbol('x'))", "F(Symbol('x', commutative=False))")
        == "unresolved-value-or-form"
    )
    assert (
        classify_pair("F(Symbol('x'))", "F(Str('x', commutative=True))")
        == "unresolved-value-or-form"
    )
    assert (
        classify_pair("F(Symbol('x'))", "F(Symbol('y', commutative=True))")
        == "unresolved-value-or-form"
    )


def test_known_fact_comparison_preserves_nondefinition_clauses():
    from just.fuzzing.hunt_adversarial import classify

    integer = "AppliedPredicate(Q.integer, Symbol('x'))"
    even = "AppliedPredicate(Q.even, Symbol('x'))"
    odd = "AppliedPredicate(Q.odd, Symbol('x'))"
    common = f"Implies({even}, {integer})"

    def compare(extra):
        return classify(
            "@get_number_facts",
            {
                "native": {"value": ["ok", f"And({common}, {extra})"], "proof": None},
                "reference": {"value": ["ok", f"And({common})"], "proof": None},
            },
        )

    assert (
        compare(f"Equivalent({integer}, Or({even}, {odd}))") == "definition-equivalent"
    )
    assert compare(f"Equivalent({integer}, Or({even}))") == "unresolved-value-or-form"
    other = odd.replace("'x'", "'y'")
    assert (
        compare(f"Equivalent({integer}, Or({even}, {other}))")
        == "unresolved-value-or-form"
    )


def test_nullspace_rounding_certificate_checks_precision_and_normalization():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import rounded_nullspace

    a = m.Matrix([[5, m.Float("1e-20", 30)], [0, 0]])
    v = m.Matrix([m.Float("-2e-21", 30), 1])
    assert rounded_nullspace(m, a, [v])["scope"] == "faithful-nullspace-rounding"
    assert rounded_nullspace(m, a, [m.Matrix([2 * v[0], 1])])["kind"] == "unknown"
    assert rounded_nullspace(m, a, [m.Matrix([v[0], 0])])["kind"] == "unknown"
    assert (
        rounded_nullspace(m, a, [m.Matrix([m.Float("-2e-21", 15), 1])])["kind"]
        == "unknown"
    )


@pytest.mark.parametrize("a", [1, 2, 3])
def test_affine_ode_hint_variation_retains_the_two_characteristic_modes(
    a, stored_sympy_reference
):
    import sympy as reference
    import sympy_bela.sympy as native

    from just.fuzzing._fuzz_adversarial_oracle import affine_ode_hints

    common = "nth_linear_constant_coeff_undetermined_coefficients"
    reference_methods = (common, "factorable")

    def problem(m):
        x = m.Symbol("x")
        f = m.Function("f")(x)
        return x, f, f.diff(x, 2) + 3 * f.diff(x) + a * f - 4

    def compute_reference():
        _, _, expr = problem(reference)
        return {
            "hints": list(reference.classify_ode(expr)),
            "solutions": [
                reference.srepr(reference.dsolve(expr, hint=hint))
                for hint in reference_methods
            ],
        }

    def assert_hints(m, expr, hints):
        assert affine_ode_hints(m, expr, hints)["scope"] == "affine-ode-hint-variation"
        assert affine_ode_hints(m, expr, hints[:-1])["kind"] == "unknown"

    def assert_solution(m, x, f, solution):
        assert solution.lhs == f
        residual = (
            solution.rhs.diff(x, 2) + 3 * solution.rhs.diff(x) + a * solution.rhs - 4
        )
        # Exact expansion can show cancellation directly, without asking for
        # a general simplification of the radical coefficient expressions.
        assert residual.expand() == 0 or m.simplify(residual) == 0
        constants = solution.rhs.free_symbols - {x}
        assert len(constants) == 2
        c1, c2 = sorted(constants, key=str)
        v, w = (solution.rhs.diff(c) for c in (c1, c2))
        assert m.simplify((v * w.diff(x) - w * v.diff(x)).subs(x, 0)) != 0

    x, f, expr = problem(native)
    assert_hints(native, expr, native.classify_ode(expr))
    assert_solution(native, x, f, native.dsolve(expr, hint=common))

    pinned = stored_sympy_reference(
        "classified hints and exact solutions for f''+3*f'+a*f=4",
        {"a": a, "methods": list(reference_methods)},
        compute_reference,
    )
    x, f, expr = problem(reference)
    assert_hints(reference, expr, tuple(pinned["hints"]))
    assert len(pinned["solutions"]) == len(reference_methods)
    for solution in pinned["solutions"]:
        assert_solution(reference, x, f, reference.sympify(solution))


def test_legendre_limit_certificate_requires_even_center_parameter():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import legendre_affine_limit

    x, r, k, e = (
        m.Symbol("x"),
        m.Symbol("r", real=True),
        m.Symbol("k", integer=True),
        m.Symbol("e", even=True),
    )
    degree = m.sin(m.Max(1, r))
    expr = (
        m.factorial(m.sqrt(2)) * m.legendre(degree, x + 3 * e / 2) * m.log(-k / 7) / x
    )
    got = (
        m.gamma(1 + m.sqrt(2))
        * m.legendre(degree, 1 + 3 * e / 2)
        * (m.log(-k) - m.log(7))
    )
    args = ([x, m.S.One], {"dir": "+-"})
    assert legendre_affine_limit(m, expr, *args, got)["scope"] == "requested-limit-germ"
    assert legendre_affine_limit(m, expr, *args, got + 1) is None
    assert (
        legendre_affine_limit(m, expr.xreplace({e: m.Symbol("e")}), *args, got) is None
    )


def test_acoth_rotation_keeps_the_designated_sign_at_zero():
    import sympy as m

    from just.fuzzing._fuzz_acoth_zero import check_substitution

    x = m.Symbol("x")
    desc = ["fn", "acoth", ["mul", ["sym", "x"], ["pow", ["const", "I"], ["int", -1]]]]
    arg = [["sym", "e"], ["int", 100]]
    for result in (m.acoth(-m.I * x, evaluate=False), m.I * m.acot(x, evaluate=False)):
        assert (
            check_substitution(m, "subs", desc, arg, result)["scope"]
            == "regular-substitution"
        )
    assert check_substitution(m, "subs", desc, arg, -m.I * m.acot(x)) is None


def _qr_symbolic_tail(m):
    x, z = m.symbols("x z")
    v = m.Symbol("r", real=True)
    pivot = x + v
    norm = m.Abs(pivot)
    a = m.Matrix([[0, 0], [pivot, x / z]])
    q = m.Matrix([0, pivot / norm])
    r = m.Matrix([[norm, x * norm / (z * x + z * v)]])
    return a, q, r, [(2 * q, r / 2), (q, m.Matrix([[norm, 0]]))]


def _qr_constant_tail(tail):
    def build(m):
        # A single supported row with a constant tail.
        x = m.Symbol("x")
        pivot = x + 1
        norm = m.Abs(pivot)
        a = m.Matrix([[0, 0], [pivot, tail]])
        q = m.Matrix([0, pivot / norm])
        r = m.Matrix([[norm, tail * norm / pivot]])
        return a, q, r, [(q, -r)]

    build.__name__ = f"_qr_constant_tail_{tail}"
    return build


@pytest.mark.parametrize(
    "build",
    [_qr_symbolic_tail, _qr_constant_tail(2), _qr_constant_tail(4)],
    ids=lambda build: build.__name__.removeprefix("_qr_"),
)
def test_rank_one_affine_qr_checks_both_factors(build):
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import rank_one_affine_qr

    a, q, r, wrong = build(m)
    assert rank_one_affine_qr(m, a, q, r)["scope"] == "generic-nonzero-qr-pivot"
    for bad_q, bad_r in wrong:
        assert rank_one_affine_qr(m, a, bad_q, bad_r) is None


def test_collect_acoth_reflection_witness_uses_expanded_dyadic_intercept():
    from fractions import Fraction

    import sympy as m

    from just.fuzzing._fuzz_acoth_zero import check_collect
    from just.fuzzing._wigner_certificates import dyadic

    desc = [
        "fn",
        "acoth",
        [
            "mul",
            ["fn", "tan", ["float", "2.0e+10", None]],
            ["add", ["rat", 3, 2], ["sym", "x"], ["sym", "z"]],
        ],
    ]
    x, z = m.symbols("x z")
    c = m.tan(m.Float("2.0e+10"))
    a = m.expand(c * (x + z + m.Rational(3, 2)))
    assert (
        check_collect(m, desc, m.acoth(a, evaluate=False))["kind"]
        == "proven-by-exact-check"
    )
    verdict = check_collect(m, desc, -m.acoth(-a, evaluate=False))
    witness = Fraction(verdict["counterexample"]["x"])
    assert verdict["kind"] == "refuted"
    assert witness != Fraction(-3, 2)
    assert dyadic(a.coeff(x)) * witness + dyadic(a.subs({x: 0, z: 0})) == 0
    assert check_collect(m, desc, -m.acoth(-a + 1, evaluate=False)) is None


def test_imaginary_sinc_certificate_requires_a_constant_offset():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import imaginary_sinc_infinity

    x, y = m.symbols("x y")
    w = m.Dummy("w", positive=True)
    expr = y + m.sinc(m.I * x)
    assert (
        imaginary_sinc_infinity(m, expr, [x, m.oo], {}, m.oo)["kind"]
        == "proven-by-exact-check"
    )
    assert (
        imaginary_sinc_infinity(m, expr, [x, m.oo], {}, y + m.sinc(m.I / w))["kind"]
        == "refuted"
    )
    assert imaginary_sinc_infinity(m, expr + x, [x, m.oo], {}, m.oo) is None
    assert imaginary_sinc_infinity(m, expr, [x, m.oo], {}, y + m.sinc(m.I / y)) is None


def test_dyadic_eigen_enclosure_checks_both_roots_and_the_zero():
    import sympy as m

    from just.fuzzing._fuzz_dyadic_eigen import check

    x = m.Symbol("x")
    a = m.Matrix([[1, 1, 0], [m.Float(16, 5), 1, 0], [x, 2, 0]])
    expected = {m.S.Zero: 1, m.Float("-3.0000001"): 1, m.Float("5.0000001"): 1}
    assert check(m, a, expected)["scope"] == "input-precision-eigenvalue-enclosure"
    assert check(m, a, {m.S.Zero: 1, m.Float(-4): 1, m.Float(4): 1}) is None
    assert check(m, a, {k: v for k, v in expected.items() if k}) is None
    assert check(m, a, {**expected, m.S.Zero: 2}) is None
    assert check(m, a, {m.S.Zero: 1, m.Float(3): 1, m.Float(5): 1}) is None
    a[0, 2] = 1
    assert check(m, a, expected) is None


def test_dyadic_binomial_requires_exact_coefficients_and_all_phases():
    import sympy as m

    from just.fuzzing._fuzz_elementary_solve import dyadic_binomial

    x, y = m.symbols("x y")
    inp = x**4 + m.Float("0.5") * y
    r = (-y / 2) ** m.Rational(1, 4)
    exact = m.FiniteSet(r, -r, m.I * r, -m.I * r)
    assert dyadic_binomial(m, inp, x, {}, exact)["scope"] == "complete-solution-set"
    assert dyadic_binomial(m, inp, x, {}, m.FiniteSet(r, -r)) is None
    assert (
        dyadic_binomial(
            m, inp, x, {}, m.FiniteSet(r, -r, m.I * r, -m.Float("0.99") * m.I * r)
        )
        is None
    )
    assert dyadic_binomial(m, inp, x, {"domain": m.S.Reals}, exact) is None


def test_cosh_full_line_enclosure_requires_the_scalar_and_unbounded_upper_end():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import cosh_full_line_enclosure

    x = m.Symbol("x")
    desc = [
        "table",
        "simplify",
        0,
        [["$s", "E", "Symbol('x') * cosh(AccumBounds(-oo, oo))"]],
        {},
    ]
    assert (
        cosh_full_line_enclosure(m, desc, x * m.AccumBounds(0, m.oo))["scope"]
        == "permitted-accumulation-enclosure"
    )
    assert cosh_full_line_enclosure(m, desc, x * m.AccumBounds(-1, 1)) is None
    assert cosh_full_line_enclosure(m, desc, m.AccumBounds(0, m.oo)) is None


def test_nonfinite_scalar_input_checks_original_arguments():
    from just.fuzzing._fuzz_atan_domain import nonfinite_scalar_input

    order = ["add", ["add", ["const", "oo"], ["sym", "m"]], ["sym", "c"]]
    argument = ["neg", ["sub", ["int", 6], ["const", "zoo"]]]
    assert (
        nonfinite_scalar_input("simplify", ["fn", "besselj", order, argument])["kind"]
        == "outside-domain"
    )
    assert (
        nonfinite_scalar_input("simplify", ["fn", "besselj", ["sym", "m"], ["int", 6]])
        is None
    )

    def expr(base):
        return [
            "sub",
            [
                "mul",
                ["add", ["fn", "log", ["int", 4], base], ["sym", "y"]],
                ["fn", "acot", ["neg", ["sym", "r"]]],
            ],
            ["sym", "e"],
        ]

    assert (
        nonfinite_scalar_input("expand", expr(["float", "1.0", 5]))["kind"]
        == "outside-domain"
    )
    assert nonfinite_scalar_input("expand", expr(["float", "2.0", 5])) is None


def test_signed_log_ray_keeps_direction_at_negative_infinity():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import (
        parameter_base_limit_at_negative_infinity,
    )

    x = m.Symbol("x")
    e = m.Symbol("e", even=True)
    r = m.Symbol("r", real=True)
    for exponent in (m.Rational(3, 4), m.Rational(5, 4)):
        base = e**exponent + m.S.Half + m.cos(m.Rational(1, 3))
        expr = base ** (x / r)
        ray = m.oo * m.sign(m.log(base) / r)
        assert (
            parameter_base_limit_at_negative_infinity(
                m, expr, [x, -m.oo], {}, m.exp(-ray)
            )["kind"]
            == "proven-by-exact-check"
        )
        assert (
            parameter_base_limit_at_negative_infinity(
                m, expr, [x, -m.oo], {}, m.exp(ray)
            )["kind"]
            == "refuted"
        )
        assert (
            parameter_base_limit_at_negative_infinity(
                m, expr, [x, m.oo], {}, m.exp(-ray)
            )
            is None
        )


def test_bessel_reciprocal_binomial_requires_all_ten_phases():
    import sympy as m

    from just.fuzzing._fuzz_elementary_solve import bessel_reciprocal_binomial

    x = m.Symbol("x")
    k = m.Symbol("k", integer=True)
    p = m.Symbol("p", positive=True)
    w = m.Symbol("w", nonzero=True)
    a = m.besseli(1 / k, p / w)
    expr = a + x**-10
    radius = a ** -m.Rational(1, 10)
    phases = [
        radius * (m.cos(t) + m.I * m.sin(t))
        for t in (m.pi * m.Rational(2 * j + 1, 10) for j in range(10))
    ]
    base = m.Complement(m.FiniteSet(*phases), m.FiniteSet(0), evaluate=False)
    assert (
        bessel_reciprocal_binomial(m, expr, x, {}, base)["scope"]
        == "complete-solution-set"
    )
    assert bessel_reciprocal_binomial(m, expr, x, {}, m.FiniteSet(*phases[:-1])) is None
    assert (
        bessel_reciprocal_binomial(
            m,
            expr,
            x,
            {},
            m.Complement(m.FiniteSet(*phases), m.FiniteSet(1), evaluate=False),
        )
        is None
    )


def test_degree_hundred_certificate_checks_each_phase():
    import sympy as m

    from just.fuzzing._fuzz_elementary_solve import degree_hundred_binomial

    x, y, z = m.symbols("x y z")
    p = m.Symbol("p", positive=True)
    a = (-1) ** z + p * y + 1 / y - 2
    expr = x**100 + a
    radius = (-a) ** m.Rational(1, 100)
    angles = (m.pi * m.Rational(j, 50) for j in range(100))
    roots = [radius * m.cos(t) + m.I * radius * m.sin(t) for t in angles]
    assert (
        degree_hundred_binomial(m, expr, x, {}, m.FiniteSet(*roots))["scope"]
        == "complete-solution-set"
    )
    assert (
        degree_hundred_binomial(m, expr, x, {}, m.FiniteSet(*roots[:-1], 2 * radius))
        is None
    )
    assert degree_hundred_binomial(m, expr, x, {}, m.FiniteSet(*roots[:-1])) is None


def test_rounded_sinc_germ_checks_every_coefficient():
    import sympy as m

    from just.fuzzing._fuzz_gen import build
    from just.fuzzing._fuzz_series_legacy import check

    pytest.importorskip("flint")
    x, y, r, k = (build(["sym", name], m) for name in "xyrk")
    n = 2**64 + 1
    c = -2 / m.Float("-2.5", 60)
    desc = [
        "add",
        [
            "fn",
            "sinc",
            [
                "add",
                ["div", ["int", -2], ["float", "-2.5", 60]],
                ["mul", ["sym", "y"], ["sym", "x"]],
            ],
        ],
        ["fn", "tan", ["mul", ["sym", "y"], ["fn", "Min", ["int", 5], ["int", 5]]]],
        [
            "sub",
            ["mul", ["fn", "cos", ["int", n]], ["sub", ["sym", "x"], ["sym", "r"]]],
            ["sym", "k"],
        ],
    ]
    t = m.Symbol("t")
    # Construct a candidate independently via the product of the sine
    # Taylor polynomial and the geometric series for the reciprocal.
    sine = m.sin(c) + t * m.cos(c) - t**2 * m.sin(c) / 2 - t**3 * m.cos(c) / 6
    jet = m.Poly(m.expand(sine * sum((-t) ** j / c ** (j + 1) for j in range(4))), t)
    offset = m.tan(5 * y) + m.cos(n) * (x - r) - k
    terms = [m.Float(jet.nth(j), 60) * (x * y) ** j for j in range(4)]
    order = m.Order(x**4, x)
    result = offset + m.Add(*terms) + order
    assert check(m, "series", desc, ["0", 4], result)["scope"] == "rounded-series-germ"
    assert check(m, "series", desc, ["0", 4], result + x**3 * y**3 / 1000) is None


def test_eta_cubic_certificate_checks_phases_and_affine_residual():
    import sympy as m

    from just.fuzzing._fuzz_elementary_solve import eta_cubic_rounding

    pytest.importorskip("flint")
    x = m.Symbol("x")
    c = m.Symbol("c", complex=True, finite=True)
    offset = 31 * m.pi**6 / 30240 - 1
    inp = x**3 + c + m.Float("1.0") - 31 * m.pi**6 / 30240
    radius = (m.Float(offset.evalf(40), 15) - c) ** m.Rational(1, 3)
    imag = m.I * m.Float("0.8660254037844386", 15) * radius
    roots = [radius, -radius / 2 + imag, -radius / 2 - imag]
    assert (
        eta_cubic_rounding(m, inp, x, roots)["scope"] == "rounded-cubic-backward-error"
    )
    assert eta_cubic_rounding(m, inp, x, [roots[0], roots[1], roots[1]]) is None
    assert eta_cubic_rounding(m, inp, x, [2 * roots[0], *roots[1:]]) is None


def test_growing_modulus_series_certificate_does_not_discard_arbitrary_floors():
    import sympy as m

    from just.fuzzing._fuzz_gen import build
    from just.fuzzing._fuzz_series_legacy import check

    x, y, n, q, k = (build(["sym", name], m) for name in ("x", "y", "n", "q", "m"))
    size = 2**64 + 1
    desc = [
        "add",
        [
            "add",
            ["mul", ["float", "-0.0", 5], ["sub", ["sym", "y"], ["int", 2]]],
            ["add", ["fn", "log", ["sym", "n"]], ["fn", "cos", ["sym", "y"]]],
        ],
        [
            "fn",
            "Mod",
            ["pow", ["div", ["const", "EulerGamma"], ["int", size]], ["rat", 1, 2]],
            [
                "add",
                ["add", ["int", 6], ["sym", "y"]],
                ["mul", ["sym", "q"], ["sym", "m"]],
                ["div", ["int", 3], ["sym", "x"]],
            ],
        ],
    ]
    root = m.sqrt(size) * m.sqrt(m.EulerGamma)
    constant = m.log(n) + m.cos(y) + root / size
    modulus = 6 + y + q * k + 3 / x
    formula = constant - modulus * m.floor(root / (size * y + m.zoo))
    assert (
        check(m, "series", desc, ["0", 4], formula)["scope"] == "requested-series-germ"
    )
    assert check(m, "series", desc, ["0", 4], formula + x) is None
    assert check(m, "series", desc, ["0", 4], constant - modulus * m.floor(y)) is None


def test_closed_cosine_quartic_requires_one_candidate_near_each_root():
    import sympy as m

    from just.fuzzing._fuzz_elementary_solve import closed_cosine_quartic

    pytest.importorskip("flint")
    x = m.Symbol("x")
    a = 10 + m.cos(m.sqrt(m.I))
    expr = m.Float(10) + m.cos(m.sqrt(m.I)) - x**4
    r = (a ** m.Rational(1, 4)).evalf(16)
    phases = [r, -r, m.I * r, -m.I * r]
    assert (
        closed_cosine_quartic(m, expr, x, {}, m.FiniteSet(*phases))["scope"]
        == "rounded-closed-quartic"
    )
    assert (
        closed_cosine_quartic(
            m, expr, x, {}, m.FiniteSet(*phases[:-1], r + m.Rational(1, 10**20))
        )
        is None
    )
    assert (
        closed_cosine_quartic(m, expr, x, {}, m.FiniteSet(*phases[:-1], 2 * phases[-1]))
        is None
    )
    assert (
        closed_cosine_quartic(m, expr, x, {"domain": m.S.Reals}, m.FiniteSet(*phases))
        is None
    )


def test_rounded_sextic_checks_all_six_roots_and_multiplicities():
    m = pytest.importorskip("sympy")
    pytest.importorskip("flint")
    from just.fuzzing._fuzz_algebraic_roots import rounded_sextic

    x = m.Symbol("x")
    p = m.Poly(x**6 / 2 + 7 * x**4 / 3 - 3 * x**2 + 1, x)
    roots = {root: 1 for root in p.nroots(n=35)}
    assert rounded_sextic(m, p, (), {}, roots)["scope"] == "rounded-closed-sextic"
    wrong_count = dict(roots)
    first, second = list(roots)[:2]
    wrong_count[first] = 2
    assert rounded_sextic(m, p, (), {}, wrong_count) is None
    duplicates = dict(roots)
    del duplicates[second]
    duplicates[first + m.Rational(1, 2**60)] = 1
    assert len(duplicates) == 6
    assert rounded_sextic(m, p, (), {}, duplicates) is None
    wrong_root = dict(roots)
    del wrong_root[first]
    wrong_root[first + 1] = 1
    assert rounded_sextic(m, p, (), {}, wrong_root) is None


def test_reciprocal_tanh_strip_rejects_duplicate_and_out_of_strip_root():
    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_elementary_solve import reciprocal_tanh_strip

    x = m.Symbol("x")
    k = m.Symbol("k", integer=True)
    e = 1 / m.tanh(4 * k * x)
    roots = [n * m.pi * m.I / (8 * k) for n in range(-7, 8, 2)]
    assert reciprocal_tanh_strip(m, e, x, roots)["kind"] == "proven-by-exact-check"
    assert reciprocal_tanh_strip(m, e, x, [*roots[:-1], roots[0]]) is None
    assert (
        reciprocal_tanh_strip(m, e, x, [*roots[:-1], 9 * m.pi * m.I / (8 * k)]) is None
    )


def test_integer_seventh_root_fiber_checks_all_phases():
    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_elementary_solve import integer_seventh_root_fiber

    x = m.Symbol("x")
    k = m.Symbol("k", integer=True)
    e = x - k**8 * x**8
    for base in (k, m.Abs(k)):
        radius = base ** m.Rational(-8, 7)
        roots = [m.S.Zero]
        for j in range(7):
            theta = 2 * j * m.pi / 7
            roots.append(radius * m.cos(theta) + m.I * radius * m.sin(theta))
        assert (
            integer_seventh_root_fiber(m, e, x, roots)["kind"]
            == "proven-by-exact-check"
        )
        assert integer_seventh_root_fiber(m, e, x, [*roots[:-1], roots[1]]) is None
        assert integer_seventh_root_fiber(m, e, x, [*roots[:-1], 2 * roots[-1]]) is None


def test_nested_ite_infinity_checker_separates_moved_and_reversed_comparison():
    import json
    from pathlib import Path

    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_gen import build
    from just.fuzzing._fuzz_raw_boolean import infinity_equivalence

    seed = Path("tests/py/fuzz/document_seeds/nested-ite-ordered-infinity.json")
    desc = json.loads(seed.read_text())["desc"]
    k, x, y, o = (build(["sym", s], m) for s in "kxyo")
    cut = k <= m.Rational(3 * 18446744073709551617, 4)
    lower, upper = m.Le(o, 5 * x * y), m.Gt(o, 5 * x * y)

    def dnf(le, gt):
        return (m.Gt(k, cut.rhs) & ~y) | (cut & lower & le) | (cut & upper & gt)

    retained = dnf(y + m.oo <= 2 * x + k, y + m.oo > 2 * x + k)
    moved = dnf(2 * x - y >= m.oo, 2 * x - y < m.oo)
    assert infinity_equivalence(m, desc, retained)["kind"] == "proven-by-exact-check"
    proof = infinity_equivalence(m, desc, moved)
    assert proof["kind"] == "refuted"
    assert proof["counterexample"]["returned"] == "undefined"


def test_xreplace_huge_acot_checks_stored_float_and_reflected_zero():
    import json
    from pathlib import Path

    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_acoth_zero import check_substitution
    from just.fuzzing._fuzz_gen import build

    seed = Path("tests/py/fuzz/document_seeds/acot-huge-intercept-xreplace.json")
    case = json.loads(seed.read_text())
    d, a = case["desc"], case["arg"]
    x, y, e = (build(["sym", name], m) for name in "xye")
    argument = build(d[2], m).xreplace({x: m.S.One})
    retained = m.acot(argument, evaluate=False)
    reflected = -m.acot(-argument, evaluate=False)
    assert check_substitution(m, "xreplace", d, a, retained)["scope"] == (
        "xreplace-at-stored-float-precision"
    )
    assert check_substitution(m, "xreplace", d, a, reflected)["kind"] == "refuted"
    c = build(d[2][1], m)
    assert retained.xreplace({y: c / 2, e: m.S.Zero}) == m.pi / 2
    assert reflected.xreplace({y: c / 2, e: m.S.Zero}) == -m.pi / 2


def test_beta_power_checker_requires_exact_exponent_and_invalid_candidate():
    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_elementary_solve import beta_power_zero_candidate

    x, y = m.symbols("x y")
    w = m.Symbol("w", nonzero=True)
    exponent = m.beta(x, w) ** m.Rational(1, 3)
    candidate = -(2 ** m.Rational(1, 3)) * y ** m.Rational(1, 3)
    got = beta_power_zero_candidate(m, (x**3 + 2 * y) ** exponent, x, [candidate])
    assert got["counterexample"] == {
        "x": "-1/2",
        "w": "-1/2",
        "y": "1/16",
        "residual": 1,
    }
    assert beta_power_zero_candidate(m, x**3 + 2 * y, x, [candidate]) is None
    assert beta_power_zero_candidate(m, (x**3 + 2 * y) ** exponent, x, [0]) is None


@pytest.mark.parametrize("slope", [-1, -2])
def test_shared_zoo_slopes_checker_rejects_collection(slope):
    import json
    from pathlib import Path

    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_raw_boolean import infinity_equivalence

    seed = Path("tests/py/fuzz/document_seeds/zoo-opposite-slopes.json")
    d = json.loads(seed.read_text())["desc"]
    d[2][3][3][2][1] = slope
    x, y, z = m.symbols("x y z")
    w = m.Symbol("w", nonzero=True)
    bounds = m.AccumBounds(-1, 1)

    def dnf(lhs, rhs):
        b, nb = m.Ne(x, bounds), m.Eq(x, bounds)
        return (~z & b) | (z & m.Eq(lhs, rhs)) | (nb & m.Ne(lhs, rhs))

    kept = dnf(w + y, m.Rational(slope, 2) * y)
    assert infinity_equivalence(m, d, kept)["kind"] == "proven-by-exact-check"
    collected = dnf(2 * w, -3 * y) if slope == -1 else dnf(w, -2 * y)
    assert infinity_equivalence(m, d, collected)["kind"] == "refuted"


@pytest.mark.parametrize("scale", [-5, -6])
def test_evalf_acot_infinite_denominator_refutes_reflection(scale):
    import json
    from pathlib import Path

    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_acoth_zero import check_approximation
    from just.fuzzing._fuzz_gen import build

    seed = Path("tests/py/fuzz/document_seeds/evalf-acot-infinite-denominator.json")
    desc = json.loads(seed.read_text())["desc"]
    desc[1][2][1][1][1] = scale
    candidate = build(desc, m).evalf(2)
    proof = check_approximation(m, desc, candidate)
    assert proof["kind"] == "refuted"
    assert proof["counterexample"]["expected"] == "-oo"
    assert check_approximation(m, desc, -candidate) is None
    x, y = m.symbols("x y")
    scale = m.Rational(-scale, 4) / (x * y)
    retained = candidate.xreplace({m.acot(scale): -m.acot(-scale, evaluate=False)})
    assert check_approximation(m, desc, retained, digits=2)["scope"] == (
        "symbolic-evalf-rounded-coefficients-10-bit"
    )
    assert check_approximation(m, desc, retained, digits=3) is None


def test_central_scale_primitive_checks_the_resonant_log_coefficient():
    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_adversarial_oracle import (
        central_scale_noncommutative_primitive,
    )

    x, y = m.symbols("x y")
    a = m.Symbol("A", commutative=False)
    n = m.Symbol("n", negative=True)
    expr = (x * y * a) ** n
    power_branch = (x * expr / (n + 1), m.Ne(n, -1))
    log = m.log(x) / (y * a)
    result = m.Piecewise(power_branch, (log, True))
    proof = central_scale_noncommutative_primitive(m, expr, x, result)
    assert proof["scope"] == "defined-local-germs-central-variable-invertible-scale"
    assert (
        central_scale_noncommutative_primitive(
            m, expr, x, m.Piecewise(power_branch, (2 * log, True))
        )
        is None
    )


def test_extended_scalar_cnf_keeps_the_imaginary_translation():
    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_raw_boolean import infinity_equivalence

    x, y, z = m.symbols("x y z")
    cut = x <= -m.EulerGamma
    desc = [
        "bool",
        "Equivalent",
        [
            "bool",
            "Or",
            [
                "rel",
                "Ne",
                ["add", ["const", "I"], ["sym", "p"], ["sym", "y"]],
                ["const", "oo"],
            ],
            ["sym", "z"],
        ],
        [
            "rel",
            "Ge",
            ["neg", ["sym", "x"]],
            ["mul", ["const", "EulerGamma"], ["int", 1]],
        ],
        ["bool", "Or", ["sym", "y"], ["sym", "x"], ["sym", "y"]],
    ]

    def cnf(endpoint):
        a = m.Ne(y, endpoint, evaluate=False)
        return (~z | cut) & (x | y | ~cut) & (z | ~x | a) & (z | ~y | a) & (cut | ~a)

    assert (
        infinity_equivalence(m, desc, cnf(m.oo - m.I))["kind"]
        == "proven-by-exact-check"
    )
    assert infinity_equivalence(m, desc, cnf(m.oo)) is None


def test_vanishing_tangent_scale_refutes_a_list_only_for_matching_equation():
    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_elementary_solve import tangent_scale_plateau
    from just.fuzzing._fuzz_gen import build

    x, k, r, j = (build(["sym", name], m) for name in "xkrm")
    scale = k + j / r
    expr = m.tan((x**3 + k) * scale)
    proof = tangent_scale_plateau(m, expr, x, [m.S.One])
    assert proof["obligation"] == "tangent-scale-loses-full-plane"
    assert expr.xreplace({k: -1, r: 1, j: 1}) == 0
    assert tangent_scale_plateau(m, m.tan(x**3 + k), x, [m.S.One]) is None


def test_cancellation_biquadratic_checks_coefficient_coherence():
    m = pytest.importorskip("sympy")
    pytest.importorskip("flint")
    from just.fuzzing._fuzz_elementary_solve import cancellation_biquadratic

    x = m.Symbol("x")
    k = m.Symbol("k", integer=True)
    expr = x**4 + k * x**2 + m.tan(1) + m.I * m.Float("1e-20")
    assert cancellation_biquadratic(m, expr, x, [m.Integer(42)])["kind"] == "refuted"
    t = m.Float("1.0000000000000001e-5", precision=53)
    inner = (
        m.Float("2.5e19", precision=53) * k**2
        - m.Float("1.5574077246549023e20", precision=53)
        - m.I
    ) ** m.Float("0.5", precision=53)
    roots = [
        a * t * m.I * m.sqrt(m.Float("5000000000.0", precision=53) * k + b * inner)
        for a in (-1, 1)
        for b in (-1, 1)
    ]
    assert (
        cancellation_biquadratic(m, expr, x, roots)["scope"]
        == "biquadratic-coefficient-backward-error"
    )
    assert cancellation_biquadratic(m, expr, x, roots[:-1]) is None


def test_beta_shift_log_certificate_only_accepts_the_finite_extension_primitives():
    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_adversarial_oracle import beta_shift_log_primitive

    x = m.Symbol("x")
    r = m.Symbol("r", real=True)
    shift = m.beta(r, -m.oo)
    integrand = m.log(x - shift)
    proof = beta_shift_log_primitive(m, integrand, x, (x - shift) * integrand - x)
    assert proof["scope"] == "finite-real-beta-extension-primitive"
    assert beta_shift_log_primitive(m, integrand, x, x * integrand - x) == proof
    assert beta_shift_log_primitive(m, integrand, x, x * integrand + x) is None
    assert (
        beta_shift_log_primitive(m, integrand, x, (x + shift) * integrand - x) is None
    )


def test_log_scaled_binomial_needs_an_exact_missing_root():
    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_elementary_solve import log_scaled_binomial

    x, z = m.symbols("x z")
    k = m.Symbol("k", integer=True)
    r = m.Symbol("r", real=True)
    expr = (k + m.log(r) + m.Float("0.5", 30)) * (x**4 + z * x) / r ** m.Float(4e10)
    roots = [m.S.Zero, (-z) ** m.Rational(1, 3)]
    proof = log_scaled_binomial(m, expr, x, roots)
    assert proof["counterexample"]["at"] == 1
    assert log_scaled_binomial(m, expr, x, [m.S.One]) is None
    assert log_scaled_binomial(m, expr / (r - m.exp(-m.S.Half)), x, roots) is None


def _zero_scale_polygamma_seed(m):
    import json

    from just.fuzzing._fuzz_gen import build

    seed = Path("tests/py/fuzz/document_seeds/solve-polygamma-zero-scale.json")
    expr = build(json.loads(seed.read_text())["desc"], m)
    x, r = (build(["sym", key], m) for key in "xr")
    return x, [
        (expr, [0], {"counterexample.at": 2}),
        (expr, [2], None),
        (expr / r, [0], None),
    ]


def _zero_scale_quartic(scale):
    def build(m):
        # The refutation uses a defined zero-scale fiber.
        x, a = m.symbols("x a")
        r = m.Symbol("r", real=True)
        j = m.Symbol("m", integer=True, nonnegative=True)
        expr = a * r * x * (x**4 + scale / m.sqrt(j) - m.Float("0.1"))
        return x, [
            (expr, [m.S.Zero], {"kind": "refuted", "counterexample.at": 10**6}),
            (expr, [10**6], None),
            (expr / r, [m.S.Zero], None),
        ]

    build.__name__ = f"_zero_scale_quartic_{scale}"
    return build


@pytest.mark.parametrize(
    "build",
    [_zero_scale_polygamma_seed, _zero_scale_quartic(1), _zero_scale_quartic(10**20)],
    ids=["polygamma_seed", "quartic_1", "quartic_1e20"],
)
def test_polygamma_zero_scale_requires_finite_source_and_missing_root(build):
    m = pytest.importorskip("sympy")
    pytest.importorskip("flint")
    from just.fuzzing._fuzz_elementary_solve import real_scale_polygamma

    x, checks = build(m)
    for expr, roots, expected in checks:
        _assert_proof(real_scale_polygamma(m, expr, x, roots), expected)


def test_nested_sinh_bound_excludes_translates_and_checks_shape():
    m = pytest.importorskip("sympy")
    pytest.importorskip("flint")
    from just.fuzzing._fuzz_elementary_solve import nested_sinh_exp_roots

    x, n = m.Symbol("x"), m.Symbol("n", negative=True)
    expr = m.sinh(4 * m.exp(x) + m.acos(-n))
    got = [m.log(m.log(m.I, evaluate=False), evaluate=False)]
    assert nested_sinh_exp_roots(m, expr, x, got)["kind"] == "refuted"
    assert nested_sinh_exp_roots(m, expr, x, [m.log(10 * m.pi * m.I / 4)]) is None
    assert nested_sinh_exp_roots(m, m.sinh(4 * x + m.acos(-n)), x, got) is None


@pytest.mark.parametrize(
    ("numerator", "denominator", "scale"), [(9, 16, 1), (27, 64, 1), (9, 16, 3)]
)
def test_bessel_zero_scale_certificate_requires_divided_roots(
    numerator, denominator, scale
):
    m = pytest.importorskip("sympy")
    pytest.importorskip("flint")
    from just.fuzzing._fuzz_elementary_solve import bessel_zero_scale_roots

    x, y = m.symbols("x y")
    r = m.Symbol("r", real=True)
    order = m.Rational(numerator, denominator)
    offset = m.besseli(order, m.Float(scale) / y)
    expr = r**4 * x**8 + offset
    a = m.besseli(m.Float(order), scale / y)
    phase = m.Float("0.923879") + m.I * m.Float("0.382683")
    roots = [m.expand_mul(phase * a ** m.Rational(1, 8) / m.sqrt(r))]
    proof = bessel_zero_scale_roots(m, expr, x, roots)
    assert proof["counterexample"]["bessel_j_zero_interval"] == [1, 6]
    assert proof["counterexample"]["y"] == ("-I/t0" if scale == 1 else "-3*I/t0")
    assert bessel_zero_scale_roots(m, expr, x, [m.S.One]) is None
    assert bessel_zero_scale_roots(m, expr + 1, x, roots) is None


@pytest.mark.parametrize("shift", [-1, -2])
def test_acot_zeta_reflection_requires_literal_negative_integer_shift(shift):
    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_acoth_zero import check_expand

    desc = [
        "fn",
        "acot",
        ["mul", ["int", 5], ["fn", "zeta", ["sym", "y"], ["int", shift]], ["int", -1]],
    ]
    y = m.Symbol("y")
    z = 5 * m.zeta(y, shift)
    direct = m.acot(-z, evaluate=False)
    reflected = -m.acot(z, evaluate=False)
    for got in (direct, reflected):
        assert check_expand(m, desc, got)["scope"] == "regular-expansion"
    assert check_expand(m, desc, m.S.Zero) is None
    desc[2][2][3][1] = 1  # Ordinary zeta has trivial zeros; no certificate.
    assert check_expand(m, desc, reflected) is None


def test_affine_log_zero_slope_certificate_checks_the_missing_root():
    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_elementary_solve import affine_log_zero_scale

    x, y, r = m.symbols("x y r")
    slope = y + r + m.S.Half
    expr = x * slope + m.log(x - m.S.Half)
    generic = m.S.Half + m.LambertW(slope * m.exp(-slope / 2)) / slope
    assert affine_log_zero_scale(m, expr, x, [generic])["kind"] == "refuted"
    assert affine_log_zero_scale(m, expr, x, [generic, m.Rational(3, 2)]) is None
    assert affine_log_zero_scale(m, expr + 1, x, [generic]) is None


@pytest.mark.parametrize("base", [3, 4])
def test_infinite_equivalence_retains_the_second_operand(base):
    import json
    from pathlib import Path

    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_raw_boolean import infinity_equivalence

    seed = Path(
        "tests/py/fuzz/document_seeds/simplify-equivalence-unbounded-operand.json"
    )
    desc = json.loads(seed.read_text())["desc"]
    desc[2][3][2][1] = base
    x, y, z = m.symbols("x y z")
    bound = 8 * m.log(2) / 3 if base == 4 else 4 * m.log(3) / 3
    dropped = m.Le(x, bound)
    proof = infinity_equivalence(m, desc, dropped)
    assert proof["counterexample"] == {
        "x": 1,
        "y": 1,
        "z": "oo",
        "expected": False,
        "returned": True,
    }
    assert infinity_equivalence(m, desc, m.Lt(x, bound)) is None
    held = m.Equivalent(
        m.Gt(3 * x / 4, m.log(base)),
        m.And(
            y,
            m.Eq(x + z - 2, m.oo * y, evaluate=False),
            m.Ne(m.sqrt(3) / 2, m.pi * x * x, evaluate=False),
        ),
        evaluate=False,
    )
    assert held.xreplace({x: 1, y: 1, z: m.oo}) is m.false


@pytest.mark.parametrize("exponent", [2, 4])
def test_three_halves_power_certificate_compares_the_entire_candidate_orbit(exponent):
    m = pytest.importorskip("sympy")
    from just.fuzzing._fuzz_elementary_solve import (
        principal_three_halves_candidate_orbit,
    )
    from just.fuzzing.hunt_adversarial import BACKENDS, classify

    x, y, p = m.symbols("x y p")
    C = m.pi**exponent * m.cosh(2**64 + 1)
    a = p + C - 12 / y
    expr = x ** m.Rational(3, 2) - a
    third = m.Rational(1, 3)
    scale = a**third
    candidates = [a ** (2 * third)] + [
        (-scale / 2 + sign * m.I * m.sqrt(3) * scale / 2) ** 2 for sign in (-1, 1)
    ]
    proof = principal_three_halves_candidate_orbit(m, expr, x, candidates)
    assert proof["scope"] == "same-cubic-candidate-orbit"
    assert (
        principal_three_halves_candidate_orbit(m, expr, x, [candidates[0]] * 3) is None
    )
    outcomes = {
        backend: {"value": ["ok", str(i)], "proof": proof}
        for i, backend in enumerate(BACKENDS)
    }
    assert classify("solve", outcomes) == "proved-equivalent"
    outcomes["native"] = {"value": ["ok", "other"], "proof": {"kind": "unknown"}}
    assert classify("solve", outcomes) == "unresolved-value-or-form"


def test_exact_integer_xor_complement_retains_both_edges():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation
    from just.fuzzing._fuzz_raw_boolean import xor_endpoint_table

    y = m.Symbol("y")
    source = m.Xor(0 >= -y, True, y > -1)
    assert (
        obligation(m, "python", "simplify", [source], {}, (y >= 0) | (y <= -1))["scope"]
        == "complete-boolean-relation"
    )
    result = obligation(m, "python", "simplify", [source], {}, (y >= 0) | (y < -1))
    assert result["counterexample"]["y"] == -1
    desc = [
        "table",
        "simplify",
        0,
        [["$s", "E", "Xor(0 >= -Symbol('y'), True, Symbol('y') > -1)"]],
        {},
    ]
    assert (
        xor_endpoint_table(m, desc, (y >= 0) | (y <= -1))["kind"]
        == "proven-by-exact-check"
    )
    assert xor_endpoint_table(m, [*desc[:-1], {"ratio": 1}], source) is None


def test_directionless_atan_mutations_remain_outside_scalar_domain():
    from just.fuzzing._fuzz_atan_domain import parse_domain, substitution_domain

    tree = ["fn", "atan", ["div", ["int", 12], ["int", 0]]]
    assert (
        parse_domain(["ptext", "latex", ["add", ["rat", 0, 2], tree]])["kind"]
        == "outside-domain"
    )
    assert parse_domain(["ptext", "latex", ["add", ["rat", 0, 0], tree]]) is None
    atan = ["fn", "atan", ["mul", ["sym", "k"], ["rat", -5, 6], ["const", "zoo"]]]
    source = [
        "fn",
        "exp",
        ["sub", atan, ["add", ["pow", ["sym", "y"], ["int", 0]], ["sym", "x"]]],
    ]
    arg = [["sym", "k"], ["float", "1e-20", None]]
    proof = substitution_domain("subs", source, arg)
    assert proof["kind"] == "outside-domain"
    assert proof["parameters"] == {"x": 0, "y": 1}
    assert substitution_domain("subs", source, [["sym", "k"], ["int", 0]]) is None


def test_square_root_sinc_regular_center_uses_the_requested_taylor_germ():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import scaled_sinc_germ

    x = m.Symbol("x")
    h, s, c = x - 1, m.sin(1), m.cos(1)
    e = m.sinc(m.sqrt(x))
    jet = (
        s
        + (c / 2 - s / 2) * h
        + (s / 4 - 3 * c / 8) * h**2
        + (7 * c / 24 - 3 * s / 16) * h**3
        + (61 * s / 384 - 95 * c / 384) * h**4
        + (841 * c / 3840 - 9 * s / 64) * h**5
        + m.Order(h**6, (x, 1))
    )
    assert scaled_sinc_germ(m, e, x, 1, 6, jet)["scope"] == "requested-series-germ"
    assert (
        scaled_sinc_germ(m, e, x, 1, 6, m.sin(m.sqrt(x)) / m.sqrt(x))["scope"]
        == "requested-series-germ"
    )
    assert scaled_sinc_germ(m, e, x, 1, 6, jet + h**5) is None


@pytest.mark.parametrize("k", [2, 3])
def test_unequality_with_opposite_slopes_keeps_complex_infinity(k):
    import sympy as m

    from just.fuzzing._fuzz_raw_boolean import opposite_slopes_table

    w, y = m.Symbol("w", nonzero=True), m.Symbol("y")
    source = f"Ne(Symbol('w', nonzero=True) + Symbol('y'), -Symbol('y') / {k})"
    case = ["table", "simplify", 0, [["$s", "E", source]], {}]
    kept = m.Ne(y / k, -w - y, evaluate=False)
    collected = m.Ne(k * w, -(k + 1) * y, evaluate=False)
    assert opposite_slopes_table(m, case, kept)["kind"] == "proven-by-exact-check"
    proof = opposite_slopes_table(m, case, collected)
    assert proof["kind"] == "refuted"
    assert kept.xreplace({w: 1, y: m.zoo}) == m.false
    assert collected.xreplace({w: 1, y: m.zoo}) == m.true


@pytest.mark.parametrize("numerator", [1, 3])
def test_complex_ratio_qr_certificate_checks_final_projection(numerator):
    import sympy_bela.sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import complex_ratio_pivot_qr

    x, z = m.symbols("x z")
    last = m.Symbol("q", rational=True)
    a = m.Matrix([[x / z, m.Rational(numerator, 4), last], [5, 0, m.exp(100)]])
    q, r = a.QRdecomposition()
    proof = complex_ratio_pivot_qr(m, a, q, r)
    assert proof["scope"] == "generic-nonzero-qr-pivot"
    r[1, 2] += 1
    assert complex_ratio_pivot_qr(m, a, q, r) is None


@pytest.mark.parametrize(("direction", "expected"), [("+", "oo"), ("-", "-oo")])
def test_power_quotient_requires_the_stationary_center_limit(direction, expected):
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import symbolic_power_limit_at_one

    x, a = m.symbols("x a")
    source = (x**a - a**x) / (x**x - a**a)
    generic = (1 - m.log(a)) / (1 + m.log(a))
    proof = symbolic_power_limit_at_one(m, source, (x, a), {"dir": direction}, generic)
    assert proof["kind"] == "refuted"
    assert proof["counterexample"]["expected"] == expected
    assert generic.xreplace({a: m.exp(-1)}) == m.zoo


@pytest.mark.parametrize("shift", [5, 6])
def test_substitution_certificate_checks_boolean_numeric_overlap(shift):
    import sympy as m

    from just.fuzzing._fuzz_raw_boolean import substitution_equivalence
    from just.fuzzing.hunt_adversarial import classify

    x, z = m.symbols("x z")
    desc = [
        "bool",
        "Xor",
        [
            "bool",
            "And",
            ["sym", "x"],
            [
                "rel",
                "Ne",
                ["sym", "x"],
                ["add", ["sym", "p"], ["int", shift], ["sym", "x"]],
            ],
        ],
        ["bool", "Xor", ["bconst", "true"], ["sym", "z"]],
    ]
    arg = [["sym", "p"], ["float", "-2.5", 5]]
    offset = m.Float("-2.5", 5) + shift
    expanded = m.Xor(m.And(x, m.Ne(x, x + offset, evaluate=False)), ~z)
    compact = m.Xor(x, ~z)
    outcomes = {}
    for side, answer in [
        ("native", expanded),
        ("dialect", expanded),
        ("reference", compact),
    ]:
        proof = substitution_equivalence(m, desc, arg, answer)
        assert proof["scope"] == "typed-boolean-substitution"
        outcomes[side] = {"value": ["ok", m.srepr(answer)], "proof": proof}
    assert classify("subs", outcomes) == "proved-equivalent"
    assert substitution_equivalence(m, desc, arg, ~compact) is None
    for xb in (0, 1):
        for zb in (m.false, m.true):
            point = {x: m.Integer(xb), z: zb}
            assert expanded.xreplace(point) == compact.xreplace(point)
    with pytest.raises(TypeError):
        expanded.xreplace({x: m.oo, z: m.false})


@pytest.mark.parametrize("shift", [6, 8])
def test_boolean_constructor_symbol_certificate_checks_actual_tree(shift):
    import sympy as m

    from just.fuzzing._fuzz_gen import build
    from just.fuzzing._fuzz_raw_boolean import affine_free_symbols
    from just.fuzzing.hunt_adversarial import classify

    def sym(name):
        return ["sym", name]

    x, y, c, p, z = map(sym, "xycpz")
    branch = [
        "bool",
        "ITE",
        y,
        ["rel", "Ge", ["sub", ["float", "-2.5", None], c], y],
        ["rel", "Lt", ["int", 3], ["fn", "chebyshevt", ["float", "0.1", 60], c]],
    ]
    desc = [
        "bool",
        "Equivalent",
        branch,
        ["bool", "Implies", ["bconst", "true"], x],
        [
            "bool",
            "Or",
            ["rel", "Ne", ["add", x, ["rat", 2, 3]], ["add", x, x]],
            ["rel", "Ne", ["mul", ["int", 1], z], ["add", p, ["int", shift], z]],
        ],
    ]
    x, y, c, p, z = (build(v, m) for v in (x, y, c, p, z))
    consequent = build(branch, m)
    guard = m.Or(
        m.Ne(x + m.Rational(2, 3), 2 * x, evaluate=False),
        m.Ne(z, p + shift + z, evaluate=False),
    )
    retained = m.Equivalent(x, consequent, guard)
    compact = m.And(x, consequent)
    outcomes = {}
    for side, expr, names in (
        ("native", retained, {c, p, x, y, z}),
        ("dialect", retained, {c, p, x, y, z}),
        ("reference", compact, {c, x, y}),
    ):
        proof = affine_free_symbols(m, desc, expr, names)
        assert proof["scope"] == "typed-boolean-constructor-symbols"
        outcomes[side] = {
            "value": ["ok", str(sorted(str(v) for v in names))],
            "proof": proof,
        }
    assert classify("free_symbols", outcomes) == "constructor-form-variation"
    assert affine_free_symbols(m, desc, retained, {c, x, y}) is None


def test_operator_modulus_is_not_a_scalar_derivative_obligation():
    from copy import deepcopy

    from just.fuzzing._fuzz_atan_domain import derivative_domain

    desc = [
        "fn",
        "Abs",
        [
            "add",
            ["int", 2**64],
            [
                "add",
                ["pow", ["sym", "A"], ["rat", -1, 2]],
                ["int", -2],
                ["fn", "Abs", ["sym", "y"]],
            ],
        ],
    ]
    assert derivative_domain(desc, "y")["kind"] == "outside-domain"
    scalar = deepcopy(desc)
    scalar[2][2][1][1][1] = "r"
    assert derivative_domain(scalar, "y") is None
    assert derivative_domain(desc, "x") is None


def test_literal_free_series_mutates_order_not_the_variable():
    from just.fuzzing._fuzz_adversarial_corpus import variant

    case = {
        "kind": "expr",
        "op": "series",
        "desc": ["fn", "cos", ["sym", "x"]],
        "arg": ["0", 4],
    }
    assert variant(case, 883) == dict(case, arg=["0", 5], mutation="series-order")


def test_operator_power_check_requires_a_constant_operator_base():
    import sympy as m

    from just.fuzzing._fuzz_adversarial_oracle import obligation
    from just.fuzzing._fuzz_ops import outcome

    case = {
        "kind": "expr",
        "op": "diff",
        "desc": ["pow", ["sym", "A"], ["sym", "x"]],
        "arg": "x",
    }
    captures = []
    assert outcome(case, m, observe=lambda *args: captures.append(args))[0] == "ok"
    adapter, op, args, kw, result = captures[0]
    assert (
        obligation(m, adapter, op, args, kw, result)["scope"]
        == "constant-operator-logarithm-germ"
    )
    assert obligation(m, adapter, op, args, kw, -result)["kind"] == "unknown"


def test_matrix_fixture_mutates_a_literal_without_changing_its_carrier():
    import ast

    from just.fuzzing._fuzz_adversarial_corpus import variant

    matrix = "((1, 2), (3, 4))"
    case = {
        "kind": "table",
        "op": "@MatrixBase.inverse_QR",
        "arg": None,
        "desc": ["table", "MatrixBase.inverse_QR", 0, [["$s", "SM", matrix]], {}],
    }
    got = variant(case, 887)
    assert got["mutation"] == "typed-numeric-literal"
    tag, carrier, text = got["desc"][3][0]
    assert (tag, carrier) == ("$s", "SM")
    assert text != matrix
    assert tuple(map(len, ast.literal_eval(text))) == (2, 2)


def test_table_symbol_scale_keeps_the_solver_variable_and_domain():
    from just.fuzzing._fuzz_adversarial_corpus import variant

    args = [["$s", "E", "sin(x) - oo"], ["$s", "E", "x"], ["$s", "E", "S.Reals"]]
    case = {
        "kind": "table",
        "op": "@solveset",
        "arg": None,
        "desc": ["table", "solveset", 0, args, {}],
    }
    got = variant(case, 887)
    assert got["mutation"] == "encoded-symbol-scale"
    assert got["desc"][3] == [["$s", "E", "sin((2*x)) - oo"], *args[1:]]
