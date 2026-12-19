"""Synthetic ODE harness fixtures; no upstream inputs, downloads or engine edits."""

import unittest

import pytest
import sympy as s

from just.benchmarks.cas_suite.ode_corpus import source_program
from just.benchmarks.cas_suite.ode_runner import classify
from just.benchmarks.cas_suite.ode_syntax import Constructor
from just.benchmarks.cas_suite.ode_verify import numeric, symbolic

PROGRAM = """from sympy import *
x = symbols("x")
y = Function("y")
ode = Eq(Derivative(y(x), x), 3*x**2)
dsolve(ode,func=y(x))"""


class ODEHarnessTests(unittest.TestCase):
    def setUp(self):
        self.c = Constructor(s)
        self.args, self.kw = self.c.program(PROGRAM)
        self.x, self.y = self.c.names["x"], self.c.names["y"]

    def test_preserve_rationals_and_nested_srepr(self):
        self.assertEqual(self.c.expression("1/7"), s.Rational(1, 7))
        eq = s.Eq(self.y(self.x), self.x**3 + s.Symbol("C1"))
        self.assertEqual(self.c.expression(s.srepr(eq)), eq)

    def test_srepr_piecewise_dummy_assumptions_and_root(self):
        x = s.Symbol("p", positive=True)
        d = s.Dummy("u", real=True)
        for value in [
            x,
            d,
            s.Float("1.23456789", precision=113),
            s.Integral(s.sin(d), (d, x)),
            s.Piecewise((x, x > 1), (0, True)),
            s.CRootOf(self.x**5 - self.x + 1, 0),
        ]:
            self.assertEqual(Constructor(s).expression(s.srepr(value)), value)

    def test_bela_hyper_parameter_vectors_in_candidates(self):
        source = "hyper(TupleArg(-1, 1), TupleArg(Rational(1, 2)), Symbol('x'))"
        self.assertEqual(
            self.c.candidate(source),
            s.hyper((-1, 1), (s.Rational(1, 2),), self.x),
        )
        with self.assertRaises(ValueError):
            self.c.expression(source)

    def test_explicit_source_binding_beats_builtin_complex(self):
        self.c.program('complex = Function("k")\n' + PROGRAM)
        self.assertEqual(self.c.expression("complex(x)"), s.Function("k")(self.x))
        self.assertEqual(
            Constructor(s).expression("complex(0, 2)"), s.sympify(complex(0, 2))
        )

    def test_undefined_source_names_not_invented(self):
        with self.assertRaises(ValueError):
            self.c.program(PROGRAM.replace("3*x**2", "missing*x"))

    def test_solve_rate_requires_same_verified_branch(self):
        from just.benchmarks.cas_suite.ode_report import has_verified_branch

        def record(a, b):
            return {
                role: {
                    "verification_result": {"branches": [{"passed": v} for v in values]}
                }
                for role, values in [("symbolic", a), ("numeric", b)]
            }

        self.assertTrue(has_verified_branch(record([False, True], [False, True])))
        self.assertFalse(has_verified_branch(record([False, True], [True, False])))
        self.assertFalse(has_verified_branch({}))

    def test_wrong_report_requires_agreeing_same_branch_checks(self):
        from just.benchmarks.cas_suite.ode_report import verified_wrong

        row = {
            "status": "numeric_mismatch",
            "symbolic": {"verification_result": {"branches": [{"ode_zero": False}]}},
            "numeric": {
                "verification_result": {
                    "branches": [
                        {
                            "refuted": True,
                            "points": [{"mismatch": True, "confirmed_errors": ["0.2"]}],
                        }
                    ]
                }
            },
        }
        self.assertTrue(verified_wrong(row))
        row["symbolic"]["verification_result"]["branches"][0]["ode_zero"] = True
        self.assertFalse(verified_wrong(row))
        row["symbolic"]["verification_result"]["branches"][0]["ode_zero"] = False
        row["numeric"]["verification_result"]["branches"][0]["points"] = []
        self.assertFalse(verified_wrong(row))

    def test_solve_cache_rejects_changed_inputs_and_code(self):
        import json
        import tempfile
        from pathlib import Path

        from just.benchmarks.cas_suite.ode_runner import load_solve_cache

        problem = {
            "id": 1,
            "internal_id": 1,
            "source_sha256": "source",
            "suite": "book",
            "class": "_linear",
            "published": {},
        }
        keys = [
            "report_pdf_sha256",
            "corpus_manifest",
            "timeout",
            "verify_timeout_each",
            "setup_timeout",
            "selected_ids",
            "python",
            "native_extensions_sha256",
        ]
        meta = {key: "same" for key in keys}
        meta["harness_sha256"] = {"construction.py": "same"}
        row = {
            **problem,
            "engine": "sympy",
            "solve": {"returned": False},
            "numeric": {"do_not_reuse": True},
        }
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "old.jsonl"
            path.write_text(json.dumps(row) + "\n")
            sidecar = path.with_suffix(".run.json")
            sidecar.write_text(json.dumps(meta))
            solves, provenance = load_solve_cache(path, meta, [problem])
            self.assertEqual(solves[(1, "sympy")], row["solve"])
            self.assertEqual(provenance["records"], 1)
            with self.assertRaises(ValueError):
                load_solve_cache(path, {**meta, "timeout": "different"}, [problem])
            with self.assertRaises(ValueError):
                load_solve_cache(
                    path,
                    {**meta, "harness_sha256": {"construction.py": "different"}},
                    [problem],
                )
            with self.assertRaises(AssertionError):
                load_solve_cache(
                    path, meta, [{**problem, "source_sha256": "different"}]
                )

    def test_published_return_gaps_rank_by_rate_not_count(self):
        from just.benchmarks.cas_suite.ode_report import published_return_gaps

        def group(n, maple, sympy_bela, sympy):
            return {
                "published": {"Maple": {"returned": maple}},
                "sympy_bela": {"attempted": n, "returned": sympy_bela},
                "sympy": {"returned": sympy},
            }

        gaps = published_return_gaps(
            {
                "large": group(200, 180, 140, 190),
                "small": group(20, 19, 9, 12),
                "tiny": group(2, 2, 0, 0),
            },
            "Maple",
        )
        self.assertEqual([g["class"] for g in gaps], ["small", "large"])
        self.assertEqual([g["vs_sympy"] for g in gaps], [7, -10])

    def test_headline_report_rejects_partial_population(self):
        from just.benchmarks.cas_suite.ode_report import audit

        with self.assertRaisesRegex(AssertionError, "complete published population"):
            audit([], {"selected_ids": [1]})

    def test_published_class_tags_are_overlapping(self):
        from just.benchmarks.cas_suite.ode_report import class_tags

        self.assertEqual(
            class_tags("[[_linear, _separable], _linear]"), ["_linear", "_separable"]
        )
        self.assertEqual(class_tags("NONE"), ["unclassified"])

    def test_no_downloaded_execution(self):
        for source in [
            "__import__('os').system('echo unsafe')",
            "x.__class__",
            "open('file')",
            "getattr(x, 'diff')",
            "Eq(\"__import__('os')\", 0)",
            "Matrix([[\"__import__('os')\"]])",
            "y(\"__import__('os')\")",
            "S(\"__import__('os')\")",
        ]:
            with self.assertRaises(ValueError):
                self.c.expression(source)
        with self.assertRaises(ValueError):
            self.c.program("import os\n" + PROGRAM)

    def test_extract_stops_before_reference_answer(self):
        lines = PROGRAM.splitlines() + ["untrusted published answer"]
        self.assertEqual(source_program(lines), PROGRAM)

    def test_symbolic_and_numeric_correct(self):
        sol = s.Eq(self.y(self.x), self.x**3 + s.Symbol("C1"))
        a = symbolic(self.args[0], sol, self.kw["func"], None, s)
        b = numeric(self.args[0], sol, self.kw["func"], None, s, 13)
        self.assertTrue(a["passed"])
        self.assertTrue(b["passed"])
        self.assertEqual(len(b["branches"][0]["points"]), 6)

    def test_wrong_exact_counterexample(self):
        bad = s.Eq(self.y(self.x), self.x**2)
        a = symbolic(self.args[0], bad, self.kw["func"], None, s)
        b = numeric(self.args[0], bad, self.kw["func"], None, s, 13)
        self.assertFalse(a["passed"])
        self.assertTrue(b["verified_wrong"])
        self.assertEqual(
            classify(
                {"returned": True},
                {"verification_result": a},
                {"verification_result": b},
            ),
            "verified_wrong",
        )

    def test_all_branches_required(self):
        solutions = [s.Eq(self.y(self.x), self.x**3), s.Eq(self.y(self.x), self.x)]
        check = numeric(self.args[0], solutions, self.kw["func"], None, s, 13)
        self.assertFalse(check["passed"])
        self.assertEqual(len(check["branches"]), 2)

    def test_ics_direct_function_application(self):
        sol = s.Eq(self.y(self.x), self.x**3 + 4)
        for expected, good in [(4, True), (5, False)]:
            report = symbolic(
                self.args[0], sol, self.kw["func"], {self.y(0): expected}, s
            )
            self.assertEqual(report["passed"], good)
            self.assertEqual(report["verified_wrong"], not good)

    def test_implicit_curve(self):
        x, y = self.x, self.y(self.x)
        ode = s.Eq(s.diff(y, x), -x / y)
        sol = s.Eq(x * x + y * y, 9)
        check = numeric(ode, sol, y, None, s, 13)
        self.assertTrue(check["passed"], check)

    def test_numeric_quadrature_not_forced_symbolically(self):
        x, y = self.x, self.y(self.x)
        t = s.Dummy("t", real=True)
        f = s.exp(-s.exp(x**2))
        sol = s.Eq(y, s.Symbol("C1") + s.Integral(s.exp(-s.exp(t**2)), (t, x)))
        check = numeric(s.Eq(s.diff(y, x), f), sol, y, None, s, 13)
        self.assertTrue(check["passed"], check)

    def test_formal_series_not_exact_wrong_answer(self):
        y = self.y(self.x)
        sol = s.Eq(y, self.x + s.O(self.x**6))
        check = numeric(s.Eq(s.diff(y, self.x), 1), sol, y, None, s, 13)
        self.assertFalse(check["passed"])
        self.assertFalse(check["verified_wrong"])
        self.assertIn("formal", check["branches"][0]["reason"])

    def test_original_singularity_is_not_a_wrong_answer(self):
        x, y = self.x, self.y(self.x)
        ode = s.Eq(s.diff(y, x), s.tan(y) / (x - 1))
        sol = s.Eq(y, s.asin(s.Symbol("C1") * (x - 1)))
        check = numeric(ode, sol, y, None, s, 1620)
        self.assertTrue(check["passed"], check)
        self.assertFalse(check["verified_wrong"])
        self.assertNotIn("1", [p["x"] for p in check["branches"][0]["points"]])

    def test_original_domain_before_cancellation(self):
        from just.benchmarks.cas_suite.ode_verify import regular_at

        x, y = self.x, self.y(self.x)
        for expr in [y / (x - 1), y * s.log(x - 1)]:
            self.assertFalse(
                regular_at([expr], {y: s.Integer(0)}, {x: s.Integer(1)}, s)
            )
            self.assertTrue(regular_at([expr], {y: s.Integer(0)}, {x: s.Integer(2)}, s))

    def test_system(self):
        x = self.x
        f, g = s.Function("f")(x), s.Function("g")(x)
        ode = [s.Eq(s.diff(f, x), g), s.Eq(s.diff(g, x), -f)]
        sol = [s.Eq(f, s.sin(x)), s.Eq(g, s.cos(x))]
        self.assertTrue(symbolic(ode, sol, [f, g], None, s)["passed"])
        self.assertTrue(numeric(ode, sol, [f, g], None, s, 13)["passed"])

    def test_numeric_assumptions(self):
        import random

        from just.benchmarks.cas_suite.ode_verify import sample_symbol

        rng = random.Random(9)
        for variable in [
            s.Symbol("p", positive=True),
            s.Symbol("n", integer=True, negative=True),
            s.Symbol("z", imaginary=True),
            s.Symbol("q", prime=True),
        ]:
            value = sample_symbol(variable, s, rng)
            self.assertTrue(
                all(
                    getattr(value, "is_" + k, None) == v
                    for k, v in variable.assumptions0.items()
                )
            )

    def test_numeric_required_after_symbolic_success(self):
        self.assertEqual(
            classify({"returned": True}, {"verification_result": {"passed": True}}, {}),
            "symbolic_only",
        )

    def test_inconclusive_not_solved(self):
        self.assertEqual(classify({"returned": True}, {}, {}), "unverified")
        self.assertEqual(classify({"status": "timeout"}, {}, {}), "timeout")


class ODECertificateTests(unittest.TestCase):
    def test_ball_residual_discriminates_exact_samples_without_rounded_inputs(self):
        from just.benchmarks.cas_suite.ode_ball import enclosure

        assert enclosure([s.exp(s.Rational(1, 3)), -s.exp(s.Rational(1, 3))], s)[
            "small"
        ]
        assert enclosure([s.Rational(1, 3), -s.Rational(1, 4)], s)["excludes_zero"]
        assert enclosure([s.Float("0.1")], s) is None

    def test_gauss_hypergeometric_ball_uses_local_series_branch(self):
        from just.benchmarks.cas_suite.ode_ball import enclosure

        half = s.Rational(1, 2)
        h = s.hyper((1, 1), (2,), half)
        check = enclosure([h, -2 * s.log(2)], s)
        assert check["small"] and not check["excludes_zero"]
        assert enclosure([h, -s.S.One], s)["excludes_zero"]
        binomial = s.hyper((-half,), (), half)
        check = enclosure([binomial, -s.sqrt(half)], s)
        assert check["small"] and not check["excludes_zero"]
        assert enclosure([s.hyper((1, 1), (2,), 2)], s) is None
        assert enclosure([s.hyper((1, 1), (-1,), half)], s) is None

    def test_implicit_initial_data_needs_regular_projection(self):
        from just.benchmarks.cas_suite.ode_verify import (
            implicit_initial_residual,
            symbolic,
        )

        x, t = s.symbols("x t")
        y = s.Function("y")
        relation = s.Eq(s.Integral(1 / (1 + t**4), (t, 1, y(x))), x - 2)
        ode = y(x).diff(x) - 1 - y(x) ** 4
        assert symbolic(ode, relation, y(x), {y(2): s.S.One}, s)["passed"]
        assert not symbolic(ode, relation, y(x), {y(3): s.S.One}, s)["passed"]
        assert (
            implicit_initial_residual(s.Eq(y(x) ** 2, x), y(x), y(0), s.S.Zero, s)
            is None
        )

    def test_numeric_implicit_ivp_samples_near_its_anchor(self):
        from just.benchmarks.cas_suite.ode_verify import numeric

        x = s.Symbol("x", real=True)
        y = s.Function("y")(x)
        ode = 2 * y * y.diff(x) - 1
        curve = s.Eq(y**2, x - 10)
        evidence = numeric(ode, curve, y, {y.func(11): s.S.One}, s, 29)
        assert evidence["passed"]
        points = evidence["branches"][0]["points"]
        assert len(points) == 6
        assert all(abs(s.Rational(p["x"]) - 11) < s.Rational(1, 8) for p in points)

    def test_parameter_piecewise_checks_all_advertised_strata(self):
        from just.benchmarks.cas_suite.ode_verify import parameter_piecewise_certificate

        x, a = s.symbols("x a")
        f = s.Function("f")(x)
        ode = f.diff(x) - x * f**a
        domain = (s.re(a) > 0) & s.Eq(s.im(a), 0)
        y = s.Piecewise((x**2 / 2, s.Eq(a, 0)), (0, domain))
        ics = {f.func(0): s.S.Zero}
        assert parameter_piecewise_certificate(ode, s.Eq(f, y), f, ics, s)["passed"]
        assert parameter_piecewise_certificate(ode, s.Eq(f, 2 * y), f, ics, s) is None
        assert parameter_piecewise_certificate(ode, s.Eq(f, y + 1), f, ics, s) is None

    def test_piecewise_symbolic_relations_without_python_truth_evaluation(self):
        x = s.Symbol("x")
        constructor = Constructor(s)
        constructor.program(PROGRAM)
        actual = constructor.expression("Piecewise((2, (x > 0) & (x <= 1)), (0, True))")
        assert actual == s.Piecewise((2, (x > 0) & (x <= 1)), (0, True))
        with self.assertRaises(ValueError):
            constructor.expression("1 & 2")


def test_kamke_sample_stratifies_each_chapter_by_exact_class():
    from just.benchmarks.cas_suite.ode_sample import kamke_chapter_sample

    rows = [
        {"id": i, "suite": "Kamke", "section": section, "class": kind}
        for i, section, kind in [
            (1, "Chapter 1, first", "A"),
            (2, "Chapter 1, additional", "A"),
            (3, "Chapter 1, first", "A"),
            (4, "Chapter 1, first", "A"),
            (5, "Chapter 2, second", "A"),
            (6, "Chapter 2, second", "B"),
            (7, "Abel ODE with constant invariant", "B"),
        ]
    ]
    sample = kamke_chapter_sample(rows)
    assert sample == kamke_chapter_sample(reversed(rows))
    assert len(set(sample["Chapter 1"]["A"])) == 3
    assert sample["Chapter 2"] == {"A": [5], "B": [6]}
    assert sample["Abel supplement"] == {"B": [7]}


def test_distribution_certificate_requires_correct_jump_and_left_trace():
    from just.benchmarks.cas_suite.ode_distribution import impulse_residual

    x = s.Symbol("x")
    f = s.Function("f")(x)
    ode = f.diff(x, 2) + 4 * f - s.DiracDelta(x)
    ics = {f.subs(x, 0): 0, s.Subs(f.diff(x), x, 0): 0}
    response = s.Heaviside(x) * s.sin(2 * x) / 2
    good = impulse_residual(ode, s.Eq(f, response), f, ics, s)
    assert good["verdict"] == "checked_distribution"
    wrong_jump = impulse_residual(ode, s.Eq(f, 2 * response), f, ics, s)
    assert wrong_jump["verdict"] == "wrong_distribution"
    assert wrong_jump["residual"] == "DiracDelta(x)"
    wrong_trace = impulse_residual(ode, s.Eq(f, response + s.cos(2 * x)), f, ics, s)
    assert wrong_trace["verdict"] == "wrong_distribution"
    assert wrong_trace["condition_residual"] == "1"
    wrong_regular = impulse_residual(ode, s.Eq(f, response + 1), f, ics, s)
    assert wrong_regular == {"verdict": "wrong_distribution", "residual": "4"}


def test_reviewed_input_reconstruction_is_scoped():
    import hashlib

    from just.benchmarks.cas_suite.ode_reviewed import reconstruct

    source = PROGRAM.replace("3*x**2", "Dirac(x - 1)")
    digest = hashlib.sha256(source.encode()).hexdigest()
    unchanged = {"id": 999, "source": source, "source_sha256": digest}
    assert reconstruct(unchanged) == (source, None)
    actual, note = reconstruct({**unchanged, "id": 566})
    assert note["original_sha256"] == digest
    assert note["constructed_sha256"] == hashlib.sha256(actual.encode()).hexdigest()
    (eq,), _ = Constructor(s).program(actual)
    assert eq.has(s.DiracDelta)


def test_formal_jet_complex_indicial_modes_are_checked_by_real_degree():
    from just.benchmarks.cas_suite.ode_series_check import formal_jet

    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode = x**2 * y.diff(x, 2) + x * y.diff(x) + y - 5 * x**2
    exact_terms = x**s.I + 1 / (x**s.I + 2 * s.I * x**s.I) + x**2
    assert (
        formal_jet(ode, s.Eq(y, exact_terms + s.O(x**6)), y, {}, s)["verdict"]
        == "checked_jet"
    )
    wrong = s.Eq(y, exact_terms + x ** (1 + s.I) + s.O(x**6))
    assert formal_jet(ode, wrong, y, {}, s)["verdict"] != "checked_jet"


def test_symbolic_ivp_normalizes_a_matched_primitive_difference():
    x = s.Symbol("x")
    y, f = (s.Function(name)(x) for name in ("y", "f"))
    body = s.Integral(f, x) - s.Integral(f, (x, 0))
    ode = y.diff(x) - f
    assert symbolic(ode, s.Eq(y, body), y, {y.subs(x, 0): 0}, s)["passed"]
    assert not symbolic(ode, s.Eq(y, body + 1), y, {y.subs(x, 0): 0}, s)["passed"]


def test_distribution_certificate_for_harmonic_forcing():
    from just.benchmarks.cas_suite.ode_distribution import impulse_residual

    x = s.Symbol("x")
    f = s.Function("f")(x)
    ode = f.diff(x, 2) + 4 * f - s.DiracDelta(x - s.pi) - s.sin(x)
    response = (s.cos(x) / 4 - s.cos(3 * x) / 12 + s.Heaviside(x - s.pi) / 2) * s.sin(
        2 * x
    ) - s.sin(x) ** 3 * s.cos(2 * x) / 3
    assert impulse_residual(ode, s.Eq(f, response), f, {}, s)["verdict"] == (
        "checked_distribution"
    )


def test_numeric_probes_prescribed_forcing_under_the_integral():
    x = s.Symbol("x")
    t = s.Dummy("t")
    y = s.Function("y")(x)
    forcing = s.Function("f")
    ode = y.diff(x) - forcing(x) * s.exp(2 * x)
    primitive = s.Integral(forcing(t) * s.exp(2 * t), (t, 0, x))
    good = numeric(ode, s.Eq(y, primitive), y, {}, s, 0)
    assert good["passed"] and "f" in good["prescribed_forcing_probes"]
    assert numeric(ode, s.Eq(y, 2 * primitive), y, {}, s, 0)["refuted"]


def test_principal_slope_certificate_requires_the_correct_chart_guard():
    from just.benchmarks.cas_suite.ode_verify import principal_slope_certificate

    x, c = s.symbols("x C1")
    y = s.Function("y")(x)
    u = s.sqrt(c / x - 1)
    ode = x * (s.sqrt(1 + y.diff(x) ** 2) + y.diff(x)) - y
    good = s.Eq(y, s.Piecewise((x * u, s.expand_complex(s.re(u)) > 0)))
    wrong = s.Eq(y, s.Piecewise((-x * u, s.re(u) > 0)))
    assert principal_slope_certificate(ode, good, y, {}, s)
    assert not principal_slope_certificate(ode, wrong, y, {}, s)


def _gauss_pulled_back(x, y):
    a, b, c = s.Rational(1, 3), s.Rational(2, 3), s.Rational(5, 3)
    z = x**2
    d = y.diff(x) / (2 * x)
    d2 = (y.diff(x, 2) - y.diff(x) / x) / (4 * z)
    ode = z * (1 - z) * d2 + (c - (a + b + 1) * z) * d - a * b * y
    return ode, s.Eq(y, s.hyper((a, b), (c,), z)), ode + y


def _gauss_terminating(x, y):
    # A terminating series is an exact polynomial.
    answer = s.Eq(y, s.hyper((-1, 1), (s.Rational(1, 2),), x))
    return y - 1 + 2 * x, answer, y - 1 + 3 * x


@pytest.mark.parametrize(
    "build",
    [_gauss_pulled_back, _gauss_terminating],
    ids=["pulled_back", "terminating"],
)
def test_gauss_residual_proves_answer_and_rejects_perturbed_ode(build):
    from just.benchmarks.cas_suite.ode_verify import gauss_residual

    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode, answer, perturbed = build(x, y)
    assert gauss_residual(ode, answer, y, s)
    assert not gauss_residual(perturbed, answer, y, s)


def _quadrature_nested_integrals(x, y):
    a, b = s.symbols("a b")
    rhs = a + s.Integral(b + s.Integral(s.exp(x**2), x), x)
    return y.diff(x, 2) - s.exp(x**2), rhs, [2 * rhs]


def _quadrature_airy_same_argument_wronskian(x, y):
    ai, bi = s.airyai(x), s.airybi(x)
    rhs = s.pi * (bi * s.Integral(ai, x) - ai * s.Integral(bi, x))
    return y.diff(x, 2) - x * y - 1, rhs, [2 * rhs, rhs.subs(x, 2 * x)]


def _quadrature_bessel_original_residual(x, y):
    u, v = s.besselj(0, x), s.bessely(0, x)
    weight = s.pi * x / 2
    body = -u * s.Integral(v * weight, x) + v * s.Integral(u * weight, x)
    return y.diff(x, 2) + y.diff(x) / x + y - 1, body, [2 * body]


@pytest.mark.parametrize(
    ("build", "assumptions"),
    [
        (_quadrature_nested_integrals, {}),
        (_quadrature_airy_same_argument_wronskian, {}),
        (_quadrature_bessel_original_residual, {"positive": True}),
    ],
    ids=["nested_integrals", "airy", "bessel"],
)
def test_explicit_quadrature_residual_by_differentiation(build, assumptions):
    from just.benchmarks.cas_suite.ode_verify import explicit_quadrature_residual

    x = s.Symbol("x", **assumptions)
    y = s.Function("y")(x)
    ode, rhs, mutants = build(x, y)
    assert explicit_quadrature_residual(ode, s.Eq(y, rhs), y, s)
    for mutant in mutants:
        assert not explicit_quadrature_residual(ode, s.Eq(y, mutant), y, s)


def _jet_laurent_bounded_tail(x, y):
    tail = s.Order(1, (x, 0))
    ode = x**2 * y.diff(x, 2) + 2 * x * y.diff(x)
    return ode, 1 / x + tail, 1 / x**2 + tail


def _jet_second_order_truncation(x, y):
    good = 1 + x**2 / 2 + x**4 / 24 + s.O(x**5)
    return y.diff(x, 2) - y, good, 1 + x**2 / 2 + s.O(x**5)


def _jet_first_order_own_cutoff(x, y):
    return y.diff(x) - y, 1 + x + x**2 / 2 + s.O(x**3), 1 + x + s.O(x**3)


def _jet_first_order_nonlinear_tail_products(x, y):
    return y.diff(x) - y**2, 1 + x + x**2 + s.O(x**3), 1 + x + s.O(x**3)


@pytest.mark.parametrize(
    "build",
    [
        _jet_laurent_bounded_tail,
        _jet_second_order_truncation,
        _jet_first_order_own_cutoff,
        _jet_first_order_nonlinear_tail_products,
    ],
    ids=lambda build: build.__name__.removeprefix("_jet_"),
)
def test_formal_jet_separates_truncation_from_wrong_coefficient(build):
    from just.benchmarks.cas_suite.ode_series_check import formal_jet

    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode, good, bad = build(x, y)
    assert formal_jet(ode, s.Eq(y, good), y, {}, s)["verdict"] == "checked_jet"
    assert formal_jet(ode, s.Eq(y, bad), y, {}, s)["verdict"] == "wrong"


def _implicit_second_order_circle(x, y):
    circle = s.Eq(y**2 + x**2, 4)
    return y**3 * y.diff(x, 2) + 4, circle, y**3 * y.diff(x, 2) + 3


def _implicit_transcendental_direct_cancellation(x, y):
    ode = s.log(x - y) * (y.diff(x) - 1) - 1
    relation = s.Eq((x - y) * s.log(x - y) + y, s.Symbol("C1"))
    return ode, relation, ode + 1


def _implicit_principal_power(d):
    def build(x, y):
        # The undifferentiated relation, not its derivative, fixes the root.
        fraction = s.Rational(1, d)
        curve = s.Eq(y ** (1 - fraction), s.exp(x) + 1)
        ode = (1 - fraction) * y.diff(x) - y + y**fraction
        return ode, curve, ode + y**fraction

    build.__name__ = f"_implicit_principal_power_{d}"
    return build


@pytest.mark.parametrize(
    "build",
    [
        _implicit_second_order_circle,
        _implicit_transcendental_direct_cancellation,
        _implicit_principal_power(2),
        _implicit_principal_power(3),
    ],
    ids=lambda build: build.__name__.removeprefix("_implicit_"),
)
def test_implicit_residual_proves_curve_and_rejects_perturbed_ode(build):
    from just.benchmarks.cas_suite.ode_verify import implicit_residual

    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode, curve, perturbed = build(x, y)
    assert implicit_residual(ode, curve, y, s)
    assert not implicit_residual(perturbed, curve, y, s)
