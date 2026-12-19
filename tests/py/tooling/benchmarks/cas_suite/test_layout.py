"""Relocated harness entry points and isolated workers use this checkout."""

import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[5]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "just"))

from just.benchmarks.cas_suite.batches import Worker, run_batch


class LayoutTests(unittest.TestCase):
    def test_worker_closes_pipes_and_reader(self):
        command = [sys.executable, "-u", "-m", "just.benchmarks.cas_suite.batch_worker"]
        worker = Worker(command, {"system": "sympy"}, ROOT, setup_timeout=30)
        worker.close()
        self.assertIsNotNone(worker.proc.poll())
        self.assertTrue(worker.proc.stdin.closed)
        self.assertTrue(worker.proc.stdout.closed)
        self.assertFalse(worker.reader.is_alive())

    def test_relocated_workers_keep_exact_integration(self):
        command = [sys.executable, "-u", "-m", "just.benchmarks.cas_suite.batch_worker"]
        request = {"id": 1, "integrand": "x", "variable": "x"}
        for system in ["sympy", "sympy_bela"]:
            with self.subTest(system=system):
                rows = list(
                    run_batch(command, {"system": system}, [request], cwd=ROOT, timeout=30)
                )
                self.assertEqual(len(rows), 1)
                problem, result, info = rows[0]
                self.assertEqual(problem, request)
                self.assertEqual(result["status"], "returned", result)
                self.assertEqual(result["result"], "x**2/2")
                self.assertFalse(result["unevaluated"])
                self.assertEqual(
                    Path(info["python"]).resolve(), Path(sys.executable).resolve()
                )
                if system.startswith("sympy_bela"):
                    self.assertTrue(
                        Path(info["module_file"]).resolve().is_relative_to(ROOT / "python")
                    )
