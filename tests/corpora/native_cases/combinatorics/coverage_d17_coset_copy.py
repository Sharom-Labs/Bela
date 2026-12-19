"""Binding/receiver errors; returned state is checked by the standalone C client."""

from _native_case_types import T

CASES = [("CosetTable.copy", [value], {}) for value in [None, 1, [], {}, T("raw")]]
CASES += [("CosetTable.copy", args, {}) for args in [[], [None, 1]]]
