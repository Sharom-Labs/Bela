"""Corrections are exact and fail closed; no actual bela output is trusted."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))
from _native_case_types import DMPV
from _native_reference_corrections import corrected_reference


class ReferenceCorrectionTests(unittest.TestCase):
    def test_exact_reference_defect_has_literal_native_expectation(self):
        self.assertEqual(
            corrected_reference(
                "DMP.sub_ground",
                [DMPV([1, 2]), 0],
                {},
                ("TypeError", "bad operand type for unary -: 'list'"),
            ),
            "DMP_Python([1, 2], ZZ)",
        )

    def test_changed_reference_is_not_silently_accepted(self):
        with self.assertRaisesRegex(AssertionError, "reference correction changed"):
            corrected_reference(
                "DMP.sub_ground", [DMPV([1, 2]), 0], {}, "DMP_Python([1, 2], ZZ)"
            )

    def test_unrelated_case_is_not_corrected(self):
        failure = ("TypeError", "bad operand type for unary -: 'list'")
        self.assertEqual(
            corrected_reference("DMP.sub_ground", [DMPV([1, 3]), 0], {}, failure),
            failure,
        )
        self.assertEqual(
            corrected_reference("DMP.add_ground", [DMPV([1, 2]), 0], {}, failure),
            failure,
        )
