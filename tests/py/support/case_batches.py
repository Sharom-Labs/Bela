"""Collect large tables as selectable pytest batches, without losing failures."""

from itertools import islice
from traceback import format_exception_only

import pytest


def case_batches(rows, *, size=500):
    """Keep row order and use stable IDs based on the first row in each batch."""
    rows = iter(rows)
    result = []
    start = 0
    while batch := tuple(islice(rows, size)):
        result.append(pytest.param(batch, id=f"from-{start}"))
        start += len(batch)
    return result


def run_cases(batch, check, *, case_id=repr):
    """Run all rows and show each failure with its case ID and own message."""
    failures = []
    skips = []
    for case in batch:
        try:
            check(case)
        except pytest.skip.Exception as exc:
            skips.append((case_id(case), str(exc)))
        except (Exception, pytest.fail.Exception) as exc:  # noqa: BLE001 - report every failure
            failures.append(
                (case_id(case), "".join(format_exception_only(exc)).rstrip())
            )
    if failures:
        lines = [f"{len(failures)} of {len(batch)} cases failed ({len(skips)} skipped)"]
        lines.extend(f"{name}: {message}" for name, message in failures)
        pytest.fail("\n".join(lines), pytrace=False)
    if skips and len(skips) == len(batch):
        pytest.skip("\n".join(f"{name}: {reason}" for name, reason in skips))
