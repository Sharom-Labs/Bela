"""SymPy's docstring examples that bela passes keep passing.

``sympy_doctests_passing.txt`` lists the docstrings (append-only; add the
new ones from ``just sympy-doctests --batch 25 --list-passing``). The run
is just/reference/sympy_doctests.py's, over every SymPy module in batches of 25
modules per process (about half a minute on the whole machine); a
docstring of a module filtered by ``SYMPY_SUITE_ONLY`` (``just test-quick``)
is checked only when its module is selected.
"""

import sys

import guard_runs
import pytest

PASSING = guard_runs.doctests_passing()
DIFFERENCES = guard_runs.suite_differences()

# The module's first test waits for the whole guard run (its fixture), which
# the per-test limit would otherwise cut short; the run's own children have
# their own timeouts (bench/sympy_suite.py, just/reference/sympy_doctests.py).
# The nightly run still checks every pinned doctest; this fixture is a full batch.
pytestmark = [pytest.mark.slow, pytest.mark.timeout(3600)]


@pytest.fixture(scope="module")
def results(cpu_pool, tmp_path_factory, request):
    directory = tmp_path_factory.mktemp("doctests")
    params = guard_runs.doctest_parameters()
    # The harness's children take pool slots themselves.
    with cpu_pool.released():
        try:
            return guard_runs.obtain(
                "doctests",
                params,
                lambda: guard_runs.doctest_results(directory),
                mode=request.config.getoption("--reference-mode"),
            )
        except guard_runs.GuardRunError as e:
            sys.stderr.write(e.output)
            pytest.fail(str(e))


@pytest.mark.parametrize("docstring", PASSING)
def test_still_passes(results, docstring):
    d = results.get(docstring)
    assert d is not None, "docstring not run"
    failure = guard_runs.guard_failure(docstring, d, DIFFERENCES, doctest=True)
    assert failure is None, failure
