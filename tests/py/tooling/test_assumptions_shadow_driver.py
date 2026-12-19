"""The shadow log validator never mistakes diagnostics for parity approval."""

import contextlib
import importlib.util
import io
import json
import tempfile
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location(
    "assumptions_shadow_driver",
    Path(__file__).resolve().parents[3] / "just" / "assumptions_shadow.py",
)
assert SPEC is not None and SPEC.loader is not None
DRIVER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(DRIVER)


class ShadowDriverTests(unittest.TestCase):
    def records(self):
        return [
            {
                "case": str(index),
                "path": "ask",
                "query": "FiniteReal",
                "native": "unknown",
                "proof_steps": 0,
                "classification": "Agreement",
                "reason": "test diagnostic",
                "review_required": False,
                "blocker": False,
                "fatal": False,
            }
            for index in range(DRIVER.EXPECTED_COMPARISONS)
        ]

    def validate(self, records, *, strict=False, strict_dialect=False):
        with tempfile.TemporaryDirectory() as directory:
            report = Path(directory) / "report.jsonl"
            report.write_text(
                "".join(json.dumps(record) + "\n" for record in records),
                encoding="utf-8",
            )
            with contextlib.redirect_stdout(io.StringIO()):
                return DRIVER.validate(report, strict, strict_dialect=strict_dialect)

    def test_clean_diagnostics(self):
        self.assertEqual(self.validate(self.records()), 0)

    def test_known_cutover_blockers_remain_red_in_strict_mode(self):
        records = self.records()
        records[0].update(
            classification="InconsistencyMismatch",
            review_required=True,
            blocker=True,
        )
        self.assertEqual(self.validate(records), 0)
        self.assertEqual(self.validate(records, strict=True), 1)

    def test_unchecked_claim_and_fatal_diagnostic_are_rejected(self):
        for change in [
            {"native": "true"},
            {"native": "rejected", "proof_steps": 1},
            {"native": "inconsistent", "proof_steps": -1},
            {"native": "false", "proof_steps": True},
            {"proof_steps": 1},
            {"fatal": True},
            {"classification": "ConflictingDefinitives"},
            {"classification": "ReferencePanic"},
            {"classification": "NativeValidationFailure"},
        ]:
            records = self.records()
            records[0].update(change)
            with self.assertRaises(RuntimeError):
                self.validate(records)

    def test_inconsistent_flags_cannot_hide_review_or_blockers(self):
        for change in [
            {"classification": "CheckedStronger"},
            {"classification": "InconsistencyMismatch", "review_required": True},
            {"classification": "Agreement", "review_required": True},
        ]:
            records = self.records()
            records[0].update(change)
            with self.assertRaisesRegex(
                RuntimeError, "inconsistent classification flags"
            ):
                self.validate(records, strict=True)

    def test_dialect_gate_requires_actual_agreement_for_every_ask(self):
        records = self.records()
        for row in records[::2]:
            row["path"] = "structural"
        self.assertEqual(self.validate(records, strict_dialect=True), 1)
        for row in records[1::2]:
            row.update(
                dialect_classification="Agreement", dialect="Unknown", legacy="Unknown"
            )
        self.assertEqual(self.validate(records, strict_dialect=True), 0)
        records[1]["dialect"] = "Truth(false)"
        with self.assertRaisesRegex(RuntimeError, "contradicts the recorded outcomes"):
            self.validate(records, strict_dialect=True)

    def test_new_categories_missing_rows_and_duplicate_keys_are_rejected(self):
        records = self.records()
        records[0]["classification"] = "Unclassified"
        with self.assertRaises(RuntimeError):
            self.validate(records)
        with self.assertRaises(RuntimeError):
            self.validate(self.records()[:-1])
        records = self.records()
        records[1] = records[0]
        with self.assertRaises(RuntimeError):
            self.validate(records)


if __name__ == "__main__":
    unittest.main()
