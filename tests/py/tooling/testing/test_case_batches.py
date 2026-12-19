"""Large table reports name every failed case without stopping at one error."""

import pytest
from case_batches import run_cases


def test_batch_reports_both_errors_and_visits_later_cases():
    visited = []

    def check(case):
        visited.append(case)
        if case == "assertion":
            assert False, "different result"
        if case == "unsupported":
            pytest.skip("not in the reference domain")
        if case == "exception":
            raise ValueError("bad argument")

    cases = ["assertion", "unsupported", "exception", "passing"]
    with pytest.raises(pytest.fail.Exception) as error:
        run_cases(cases, check, case_id=str)
    assert visited == cases
    message = str(error.value)
    assert "assertion: AssertionError: different result" in message
    assert "exception: ValueError: bad argument" in message
    assert "1 skipped" in message
