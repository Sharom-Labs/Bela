"""Milestone counts stay pinned and never equate registration with proof."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))
from just.native import native_milestone as m


class NativeMilestoneTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.out = self.root / "milestone"
        self.raw = self.root / "current.json"
        self.probe = {
            "versions": {"sympy": "1.14.0"},
            "errors": [],
            "targets": {
                "old": {"op": "Old.method", "kind": "method", "group": "core"},
                "new": {"op": None, "kind": "method", "group": "core"},
                "excluded": {
                    "op": None,
                    "python_only": "runtime",
                    "kind": "function",
                    "group": "core",
                },
            },
        }
        m.write(self.out / "baseline-probe.json", self.probe)
        m.write(self.out / "baseline-audit.json", {"source": "pinned"})
        m.write(
            self.out / "baseline.json",
            {
                "probe_sha256": m.digest(self.out / "baseline-probe.json"),
                "audit_sha256": m.digest(self.out / "baseline-audit.json"),
                "eligible_sha256": m.cohort_hash(["old", "new"]),
                "registered": 1,
                "milestone": 2,
                "versions": self.probe["versions"],
            },
        )
        m.write(self.raw, self.probe)

    def reconcile(self):
        return m.reconcile(self.out, self.raw, self.root)

    def test_registration_alone_does_not_advance_verified_count(self):
        self.probe["targets"]["new"]["op"] = "New.method"
        m.write(self.raw, self.probe)
        targets, progress = self.reconcile()
        self.assertEqual(targets["new"]["state"], "registered_unverified")
        self.assertEqual(progress["verified_original_cohort"], 1)
        self.assertEqual(progress["registered_original_cohort"], 2)
        self.assertFalse(progress["milestone_numerically_met"])

    def test_original_denominator_survives_new_exclusion(self):
        self.probe["targets"]["new"]["python_only"] = "not a migration"
        m.write(self.raw, self.probe)
        targets, progress = self.reconcile()
        self.assertIn("new", targets)
        self.assertEqual(progress["original_eligible"], 2)

    def test_reference_change_and_missing_targets_are_rejected(self):
        self.probe["versions"]["sympy"] = "master"
        m.write(self.raw, self.probe)
        with self.assertRaisesRegex(ValueError, "version changed"):
            self.reconcile()
        self.probe["versions"]["sympy"] = "1.14.0"
        del self.probe["targets"]["new"]
        m.write(self.raw, self.probe)
        with self.assertRaisesRegex(ValueError, "disappeared"):
            self.reconcile()

    def test_baseline_cannot_be_overwritten_or_edited(self):
        with self.assertRaisesRegex(ValueError, "already exists"):
            m.initialize(self.out, self.raw, self.root)
        m.write(self.out / "baseline-probe.json", {})
        with self.assertRaisesRegex(ValueError, "probe changed"):
            self.reconcile()

    def test_missing_or_changed_execution_proof_is_rejected(self):
        m.write(self.out / "clusters" / "new.json", {"id": "new", "targets": ["new"]})
        proof = {"status": "passed", "targets": ["new"]}
        path = self.out / "checkpoints" / "new.json"
        m.write(path, proof)
        with self.assertRaisesRegex(ValueError, "missing implementation"):
            self.reconcile()
        for field in (
            "implementation",
            "reference",
            "both_adapters",
            "real_c",
            "protocols",
        ):
            proof[field] = ["reviewed evidence"]
        log = self.root / "result.log"
        log.write_text("passed\n")
        proof["records"] = [{"log": "result.log", "sha256": m.digest(log), "exit": 0}]
        m.write(path, proof)
        with self.assertRaisesRegex(ValueError, "not registered"):
            self.reconcile()
        self.probe["targets"]["new"]["op"] = "New.method"
        m.write(self.raw, self.probe)
        targets, progress = self.reconcile()
        self.assertEqual(targets["new"]["state"], "verified_new")
        self.assertTrue(progress["milestone_numerically_met"])
        log.write_text("failed\n")
        with self.assertRaisesRegex(ValueError, "changed log"):
            self.reconcile()

    def test_markdown_report_uses_reconciled_counts_and_named_dependencies(self):
        m.write(
            self.out / "clusters" / "selected.json",
            {
                "id": "selected",
                "status": "in progress",
                "targets": ["new"],
                "next_dependencies": ["real ownership protocol"],
            },
        )
        targets, progress = self.reconcile()
        report = m.render_progress(targets, progress, self.out, self.root)
        self.assertIn(
            f"| Verified original-cohort targets | {progress['verified_original_cohort']} |",
            report,
        )
        self.assertIn("real ownership protocol", report)
        self.assertIn("in progress", report)
        self.assertIn("registration is not verification", report)
        self.assertIn("| Subsystem | Original eligible", report)
        self.assertNotIn("usage-weighted registration coverage", report)

    def test_cluster_cannot_add_excluded_or_duplicate_targets(self):
        p = self.out / "clusters" / "bad.json"
        for targets in (["excluded"], ["new", "new"]):
            m.write(p, {"id": "bad", "targets": targets})
            with self.assertRaisesRegex(ValueError, "invalid/duplicate"):
                self.reconcile()
