"""Synthetic fixtures only: no third-party corpus redistribution in tests."""

# Repository paths for directly executed tooling tests.
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[5]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "just"))

import io
import json
import threading
import unittest
from fractions import Fraction
from types import SimpleNamespace
from unittest.mock import patch

from just.benchmarks.cas_suite.corpus import parse_source
from just.benchmarks.cas_suite.runner import main as runner_main
from just.benchmarks.cas_suite.runner import summarize, supervise, wanted
from just.benchmarks.cas_suite.verify import (
    number,
    numeric_branch,
    substitutions,
    verify,
)
from just.benchmarks.cas_suite.worker import main as worker_main
from just.benchmarks.cas_suite.worker import parse_expression, tree_size


class CorpusTests(unittest.TestCase):
    def test_literal_rows_no_execution_and_duplicates(self):
        rows = parse_source(
            'raise RuntimeError("must never execute")\n'
            'x = symbols("x")\nlst = [["x", x, 1, "x**2/2"], ["x", x, 1, "x**2/2"]]',
            "SYMPY/synthetic/example.py",
        )
        self.assertEqual([r.number for r in rows], [1, 2])
        self.assertEqual(rows[0].suite, "synthetic/example")
        self.assertEqual(rows[0].integrand, "x")
        self.assertEqual(rows[0].variable, "x")

    def test_reject_dynamic_or_bad_rows(self):
        for text in [
            "lst = make_rows()",
            "lst=[]",
            'lst=[[fn(), x, 1, "x"]]',
            'lst=[["x", fn(), 1, "x"]]',
            'lst=[["x", x]]',
        ]:
            with self.subTest(text=text), self.assertRaises((ValueError, TypeError)):
                parse_source(text, "SYMPY/test.py")


class ParserTests(unittest.TestCase):
    def test_exact_rationals_not_python_floats(self):
        backend = SimpleNamespace(Integer=Fraction)
        self.assertEqual(parse_expression("1/2 + 1/3", backend), Fraction(5, 6))
        self.assertEqual(parse_expression("-2**(-3)", backend), Fraction(-1, 8))

    def test_untrusted_syntax_rejected(self):
        backend = SimpleNamespace(Integer=Fraction)
        for text in [
            '__import__("os")',
            "a.b",
            "[x for x in y]",
            "f(1)",
            "sqrt(1, evaluate=False)",
            "True",
            "x[0]",
        ]:
            with self.subTest(text=text), self.assertRaises(ValueError):
                parse_expression(text, backend)

    def test_tree_not_dag_size(self):
        atom = SimpleNamespace(args=())
        pair = SimpleNamespace(args=(atom, atom))
        self.assertEqual(tree_size(SimpleNamespace(args=(pair, pair))), (7, 4))


class WorkerTests(unittest.TestCase):
    def run_worker(self, derivative=2, unevaluated=False, integration_error=False):
        result = SimpleNamespace(args=(), has=lambda typ: unevaluated)

        def integrate(f, x):
            if integration_error:
                raise RuntimeError("integration failed")
            return result

        def diff(f, x):
            if derivative is None:
                raise RuntimeError("verification failed")
            return Fraction(derivative)

        backend = SimpleNamespace(
            __version__="test",
            Integer=Fraction,
            Symbol=lambda n: n,
            Integral=object(),
            integrate=integrate,
            diff=diff,
            simplify=lambda v: v,
        )
        output = io.StringIO()
        with (
            patch.dict(
                sys.modules,
                {
                    "sympy_bela": SimpleNamespace(
                        sympy=backend, __version__=backend.__version__
                    ),
                    "sympy_bela.sympy": backend,
                },
            ),
            patch(
                "just.benchmarks.cas_suite.worker.verify",
                side_effect=lambda result, f, x, s, *args, **kwargs: {
                    "status": "solved"
                    if s.simplify(s.diff(result, x) - f) == 0
                    else "unverifiable",
                    "verification": "zero"
                    if s.simplify(s.diff(result, x) - f) == 0
                    else "unknown",
                },
            ),
            patch("sys.stdin", io.StringIO('{"integrand":"2", "variable":"x"}')),
            patch("sys.stdout", output),
        ):
            worker_main()
        return json.loads(output.getvalue().splitlines()[-1].removeprefix("CAS_EVENT "))

    def test_only_zero_derivative_residual_is_solved(self):
        self.assertEqual(self.run_worker()["status"], "solved")
        self.assertEqual(self.run_worker(derivative=3)["status"], "unverifiable")

    def test_unevaluated_not_verified(self):
        row = self.run_worker(unevaluated=True, derivative=None)
        self.assertEqual(row["status"], "unevaluated")
        self.assertEqual(row["verification"], "not_attempted")

    def test_verification_error_separate_from_integration_error(self):
        self.assertEqual(self.run_worker(derivative=None)["status"], "unverifiable")
        row = self.run_worker(integration_error=True)
        self.assertEqual(row["status"], "error")
        self.assertEqual(row["error_phase"], "integrate")


class VerifierTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        import sympy_bela.sympy as s

        cls.s = s
        cls.x, cls.n, cls.a, cls.b = s.symbols("x n a b")

    def test_default_complements_ne_equality(self):
        s, x, n = self.s, self.x, self.n
        f = x**n
        F = s.Piecewise((x ** (n + 1) / (n + 1), s.Ne(n, -1)), (s.log(x), True))
        r = verify(F, f, x, s)
        self.assertEqual(r["status"], "solved")
        self.assertEqual(r["verification_branches"][1]["substitutions"], {"n": "-1"})

    def test_piecewise_without_default_is_undefined_outside(self):
        # No True branch: outside its conditions the result claims nothing,
        # so the uncovered set is neither checked nor a mismatch.
        s, x = self.s, self.x
        F = s.Piecewise((x**2 / 2, x > 0))
        r = verify(F, x, x, s)
        self.assertEqual(r["status"], "solved")
        self.assertEqual(r["verification_branches"][-1]["symbolic"], "undefined")
        r = verify(s.Piecewise((x**3, x > 0)), x, x, s)
        self.assertEqual(r["status"], "numerically_inconsistent")

    def test_conjunction_and_linear_solved_equality(self):
        s, x, a, b = self.s, self.x, self.a, self.b
        cond = s.And(s.Eq(2 * a + b, 0), s.Eq(b, 2))
        mapping = substitutions(cond, x, s)
        self.assertEqual(mapping, {a: s.Integer(-1), b: s.Integer(2)})
        F = s.Piecewise((x, cond), ((a + b) * x, True))
        self.assertEqual(verify(F, a + b, x, s)["status"], "solved")

    def test_no_root_selection_or_zero_coefficient_assumption(self):
        s, x, a, b = self.s, self.x, self.a, self.b
        self.assertEqual(substitutions(s.Eq(a * a, 1), x, s), {})
        self.assertEqual(substitutions(s.Eq(a * b, 0), x, s), {})

    def test_unique_repeated_polynomial_root(self):
        s, x, a, b = self.s, self.x, self.a, self.b
        self.assertEqual(substitutions(s.Eq(a * b - (a + b) ** 2 / 4, 0), x, s), {a: b})
        self.assertEqual(substitutions(s.Eq((a - b) ** 3, 0), x, s), {a: b})

    def test_numeric_agreement_is_never_proof_and_is_seeded(self):
        s, x = self.s, self.x

        # Mask ONLY symbolic simplification: numeric evaluation is the real engine.
        class Backend:
            def __getattr__(self, name):
                return getattr(s, name)

            def simplify(self, expr):
                return s.Integer(1) if expr == 0 else s.simplify(expr)

        r = verify(x * x / 2, x, x, Backend(), "seed")
        self.assertEqual(r["status"], "numerically_consistent")
        self.assertEqual(r, verify(x * x / 2, x, x, Backend(), "seed"))
        checks = r["verification_branches"][0]["numeric"]["checks"]
        self.assertEqual([c["kind"] for c in checks], ["real"] * 3 + ["complex"] * 3)

    def test_simplifier_exception_still_allows_numeric_filter(self):
        s, x = self.s, self.x

        class Backend:
            def __getattr__(self, name):
                return getattr(s, name)

            def simplify(self, expr):
                if expr == 0:
                    raise ArithmeticError("symbolic backend unavailable")
                return s.simplify(expr)

        r = verify(x * x / 2, x, x, Backend())
        self.assertEqual(r["status"], "numerically_consistent")
        self.assertEqual(r["verification_branches"][0]["symbolic"], "error")

    def test_wrong_answer_and_condition_satisfying_samples(self):
        s, x, n = self.s, self.x, self.n
        F = s.Piecewise((2 * x, s.Eq(n, -1)), (n * x, True))
        r = verify(F, n, x, s, "wrong")
        self.assertEqual(r["status"], "numerically_inconsistent")
        check = r["verification_branches"][0]["numeric"]["checks"][-1]
        self.assertEqual(check["values"]["n"], "-1")
        self.assertGreater(float(check["confirmed_relative_error"]), 1e-12)

    def test_precision_and_poles(self):
        import mpmath as mp

        s, x = self.s, self.x
        with mp.workdps(50):
            self.assertLess(
                abs(number(s.Rational(1, 3), {}, s) - mp.mpf(1) / 3), mp.mpf("1e-29")
            )
        r = numeric_branch(1 / x, 1 / x, s.true, {}, x, s, "poles")
        self.assertEqual(r["status"], "consistent")
        self.assertEqual(len(r["checks"]), 6)
        self.assertTrue(all(c["values"]["x"] != "0" for c in r["checks"]))
        self.assertEqual(
            numeric_branch(s.oo, s.Integer(1), s.true, {}, x, s, "bad")["status"],
            "unavailable",
        )

    def test_never_specialize_parameter_along_differentiation_variable(self):
        s, x, a = self.s, self.x, self.a
        self.assertEqual(substitutions(s.Eq(a, x), x, s), {})
        F = s.Piecewise((a * a, s.Eq(a, x)), (x * x, True))
        self.assertNotEqual(verify(F, 2 * x, x, s)["status"], "solved")

    def test_unavailable_numeric_is_not_a_pass(self):
        s, x = self.s, self.x
        # An undefined function has neither a derivative identity nor evalf support.
        r = verify(s.Function("unknown")(x), x, x, s)
        self.assertEqual(r["status"], "unverifiable")

    def test_non_equality_branch_verified_generically(self):
        s, x = self.s, self.x
        F = s.Piecewise((x * x / 2, x > 0), (x * x / 2 + 1, True))
        self.assertEqual(verify(F, x, x, s)["status"], "solved")


class SupervisorTests(unittest.TestCase):
    def run_code(self, code, **kwargs):
        return supervise(
            [sys.executable, "-u", "-c", code], {"integrand": "x"}, **kwargs
        )

    def test_verified_result_protocol(self):
        row = self.run_code(
            'print(\'CAS_EVENT {"event":"done", "status":"solved", '
            '"process_cpu_seconds":0.01, "leaf_size":3, "verification":"zero"}\', flush=True)'
        )
        self.assertEqual(row["status"], "solved")
        self.assertEqual(row["leaf_size"], 3)
        self.assertEqual(row["returncode"], 0)

    def test_integrate_timeout_kills_worker(self):
        row = self.run_code(
            'import time; print(\'CAS_EVENT {"event":"phase", "phase":"integrate", '
            '"process_cpu_seconds":0.0}\', flush=True); time.sleep(30)',
            timeout=0.025,
        )
        self.assertEqual(row["status"], "timeout")
        self.assertEqual(row["error_phase"], "integrate")
        self.assertIsNotNone(row["returncode"])
        self.assertLess(row["process_wall_seconds"], 10)
        self.assertIsNotNone(row["process_cpu_seconds"])

    def test_verify_timeout_not_solved_or_integration_timeout(self):
        row = self.run_code(
            'import time; print(\'CAS_EVENT {"event":"phase", "phase":"verify", '
            '"process_cpu_seconds":0.0, "leaf_size":4, "integration_wall_seconds":0.02}\', '
            "flush=True); time.sleep(30)",
            verify_timeout=0.025,
        )
        self.assertEqual(row["status"], "unverifiable")
        self.assertEqual(row["verification"], "timeout")
        self.assertEqual(row["leaf_size"], 4)
        self.assertEqual(row["integration_wall_seconds"], 0.02)

    def test_setup_timeout_is_not_cas_timeout(self):
        row = self.run_code("import time; time.sleep(30)", setup_timeout=0.04)
        self.assertEqual(row["status"], "error")
        self.assertEqual(row["error_phase"], "startup")

    def test_crash_is_error(self):
        row = self.run_code(
            'import sys; print("crash detail", flush=True); sys.exit(7)'
        )
        self.assertEqual(row["status"], "error")
        self.assertEqual(row["returncode"], 7)
        self.assertIn("crash detail", row["worker_output_tail"])

    def test_interrupt_stops_child(self):
        abort = threading.Event()
        abort.set()
        row = self.run_code("import time; time.sleep(30)", abort=abort)
        self.assertEqual(row["status"], "error")
        self.assertEqual(row["error"], "interrupted")

    def test_row_filters(self):
        args = SimpleNamespace(start=3, end=7, only=None)
        self.assertEqual([n for n in range(10) if wanted(n, args)], [3, 4, 5, 6, 7])
        args = SimpleNamespace(start=None, end=None, only=[2, 9])
        self.assertEqual([n for n in range(10) if wanted(n, args)], [2, 9])
        with self.assertRaises(SystemExit), patch("sys.stderr", io.StringIO()):
            runner_main(["--only", "1,x", "--list"])

    def test_reject_bad_status(self):
        # Unknown statuses, and numeric or solved claims without evidence.
        for status in [
            "maybe",
            "numerically_consistent",
            "numerically_inconsistent",
            "solved",
        ]:
            with self.subTest(status=status):
                row = self.run_code(
                    'print(\'CAS_EVENT {"event":"done", "status":"' + status + "\"}')"
                )
                self.assertEqual(row["status"], "error")

    def test_progress_retained_without_extending_deadline(self):
        row = self.run_code(
            'import time; print(\'CAS_EVENT {"event":"phase", "phase":"verify", "process_cpu_seconds":0}\\n'
            'CAS_EVENT {"event":"progress", "verification_branches":[{"symbolic":"unknown"}]}\', '
            "flush=True); time.sleep(30)",
            verify_timeout=0.025,
        )
        self.assertEqual(row["status"], "unverifiable")
        self.assertEqual(row["verification_branches"][0]["symbolic"], "unknown")

    def test_summary_denominator_keeps_every_status(self):
        rows = []
        for i, status in enumerate(
            [
                "solved",
                "unevaluated",
                "unverifiable",
                "timeout",
                "error",
                "numerically_consistent",
                "numerically_inconsistent",
            ],
            1,
        ):
            rows.append(
                {
                    "suite": "example",
                    "number": i,
                    "status": status,
                    "leaf_size": 3,
                    "integration_cpu_seconds": 0.1,
                    "integration_wall_seconds": 0.2,
                }
            )
        result = summarize(rows)["example"]
        self.assertEqual(result["attempted"], 7)
        self.assertAlmostEqual(result["verified_solve_percent"], 100 / 7)
        self.assertEqual(result["selected_problem_numbers"], list(range(1, 8)))
        json.dumps(result)


if __name__ == "__main__":
    unittest.main()
