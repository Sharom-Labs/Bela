"""SymPy's own tests that bela passes keep passing.

``sympy_suite_passing.txt`` lists them; regenerate it with
``just sympy-suite --list-passing > tests/py/sympy_suite_passing.txt``
after making more of them pass. The files run in parallel (see
``run_files``), in one run of the whole list (``guard_runs``).
"""

import guard_runs
import pytest

PASSING = guard_runs.suite_passing()
DIFFERENCES = guard_runs.suite_differences()

# The module's first test waits for the whole guard run (its fixture), which
# the per-test limit would otherwise cut short; the run's own children have
# their own timeouts (bench/sympy_suite.py, just/reference/sympy_doctests.py).
# Every assertion shares a full guarded-suite run, not a cached oracle.
pytestmark = [pytest.mark.slow, pytest.mark.timeout(3600)]


@pytest.fixture(scope="module")
def results(cpu_pool, request):
    slow = request.config.getoption("--slow")
    mode = request.config.getoption("--sympy-suite-mode")
    run_id = request.config._reference_run_id
    params = guard_runs.suite_parameters(slow, mode)
    # The suite's children take pool tokens themselves.
    with cpu_pool.released():
        return guard_runs.obtain(
            "suite",
            params,
            lambda: guard_runs.suite_results(slow, mode, run_id),
            mode=request.config.getoption("--reference-mode"),
        )


@pytest.mark.parametrize("test", PASSING)
def test_still_passes(results, test):
    file, name = test.split("::", 1)
    if results[file].get(name) == "skip(slow)":
        pytest.skip("SymPy @slow test (run with --slow / just test-full)")
    failure = guard_runs.guard_failure(test, results[file].get(name), DIFFERENCES)
    assert failure is None, failure
