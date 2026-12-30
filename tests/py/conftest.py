# Repository paths for directly executed tooling scripts.
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))

import gc
import os
import uuid
from collections import Counter
from contextlib import contextmanager

import pytest

ROOT = Path(__file__).parents[2]

# SymPy's reference ground types are pure Python (see the justfile): with
# python-flint installed (the Arb referee's dev dependency) SymPy would pick
# flint's, before any test imports it.
os.environ.setdefault("SYMPY_GROUND_TYPES", "python")

# Make the benchmark workloads importable from tests.
sys.path.insert(0, str(ROOT / "bench"))
sys.path.insert(0, str(ROOT / "just"))

import slots

# Property tests (Hypothesis): regular runs use a small, fixed-seed profile so
# they stay fast and reproducible; the nightly full run sets
# BELA_HYPOTHESIS_PROFILE=nightly for many random examples. A test's own
# @settings still overrides these.
from hypothesis import settings as _hypothesis_settings

_hypothesis_settings.register_profile(
    "gate", max_examples=25, derandomize=True, deadline=None, database=None
)
_hypothesis_settings.register_profile(
    "nightly", max_examples=500, deadline=None, database=None
)
_hypothesis_settings.load_profile(os.environ.get("BELA_HYPOTHESIS_PROFILE", "gate"))

# Each test runs on one of the command's CPU slots (just/slots.py): its
# private slots, shared with the SymPy-suite guard's file children, so a
# `pytest -n k` run stays within the k slots it holds. Only while running a
# test: an idle xdist worker must not hold one while the guard waits. A bare
# `pytest` (run without just) holds a machine-wide slot per running test.
# Set thread limits before test-module collection imports numerical libraries.
os.environ.update(slots.limit_threads(os.environ))
_HELD: list = []

# Collection allocates millions of objects and drops almost none: the garbage
# collector only walks them again and again (a sixth of the time). It is on
# again, with all of them set aside, before the first test
# (pytest_collection_finish).
gc.disable()

from just.testing.pytest_import_paths import compact_checkout_paths
from just.testing.pytest_slot_batch import SlotBatch

# Every test has a time limit it fails at, whatever it is stuck in (default
# 300 s; @pytest.mark.timeout(seconds) for a known-slow test).
pytest_plugins = [
    "just.testing.pytest_report_blobs",
    "just.testing.pytest_durations",
    "just.testing.pytest_hard_timeout",
    "just.testing.pytest_slow",
]

_SLOT_BATCH = SlotBatch(_HELD, slots.take_unit)
_SLOT_QUEUE = None
_SLOT_TIMELINE = None
_CHECKOUT_IMPORT_PATHS = frozenset((str(ROOT.resolve()), str(ROOT.resolve() / "just")))


def pytest_sessionstart(session):
    global _SLOT_QUEUE, _SLOT_TIMELINE
    _SLOT_TIMELINE = session.config.pluginmanager.getplugin("worker-timeline")
    if hasattr(session.config, "workerinput"):
        import orphan_watch
        from xdist.remote import WorkerInteractor

        orphan_watch.start()  # never outlive the controller

        for plugin in session.config.pluginmanager.get_plugins():
            if isinstance(plugin, WorkerInteractor):
                _SLOT_QUEUE = plugin.torun
                break


def pytest_collection_finish(session):
    """Leave everything collection made (both engines' modules and every
    collected test) out of later garbage collections, as the SymPy-suite
    children do (bench/_suite_process.py). Each full collection, such as a
    GC test's own ``gc.collect()``, otherwise traverses all of it: the
    GC-heavy core and polys files ran in half the time. Objects tests
    create are collected as before."""
    import gc

    # Hypothesis registers its global PRNG on first use and checks, through
    # gc.get_referrers (which skips frozen objects), that something keeps it
    # alive. Register it while its referrers are still visible.
    from hypothesis.internal.entropy import deterministic_PRNG

    with deterministic_PRNG():
        pass
    gc.enable()
    gc.collect()
    gc.freeze()


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector):
    try:
        return (yield)
    finally:
        if isinstance(collector, pytest.Module):
            compact_checkout_paths(sys.path, _CHECKOUT_IMPORT_PATHS)


def _already_queued(item, nextitem):
    if nextitem is None:
        return False
    if not hasattr(item.config, "workerinput"):
        return True
    if _SLOT_QUEUE is None:
        return False
    # xdist consumes one lookahead before starting its next known item. Do
    # not retain a slot if that receive could block on the controller.
    with _SLOT_QUEUE.lock() as pending:
        return bool(pending)


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_protocol(item, nextitem):
    if _SLOT_TIMELINE is not None and not _HELD:
        start = time.monotonic()
        _SLOT_BATCH.enter()
        _SLOT_TIMELINE.slot_wait(start, time.monotonic())
    else:
        _SLOT_BATCH.enter()
    try:
        yield
    finally:
        _SLOT_BATCH.finish(queued=_already_queued(item, nextitem))


def pytest_runtest_teardown(item, nextitem):
    """Leaving a test module, clear both engines' caches.

    Equal objects need not be identical: a symbol named by a Lark
    ``Token`` (the LaTeX parser's), or one given the same assumptions in
    another order, equals ``Symbol('a')`` (``Symbol('n', integer=True,
    positive=True)``) but prints differently in ``srepr``. A cache (SymPy's
    or bela's) can hand out such an equal object made earlier in the
    process, so a module comparing ``srepr`` with live SymPy would depend
    on which modules ran before it in the same worker
    (``test_hyperexpand_meijer``, ``test_scaling_inverse``,
    ``test_matexpr_misc`` did). Each module starts from empty caches.

    Likewise the printers' global settings: ``init_printing`` (the
    IPython formatting tests) leaves ``Printer._global_settings`` set, as
    SymPy's does, and a later module then printed through the Python
    printer classes (``test_print_parity``'s Python values differed from
    C). Each module starts from the default (empty) global settings.
    """
    if nextitem is not None and nextitem.path == item.path:
        return
    for name in ("sympy_bela", "sympy"):
        if lib := sys.modules.get(name):
            lib.core.cache.clear_cache()
        # An unloaded printer cannot have settings to reset. Importing it here
        # would load the entire deferred bela facade after a core-only test.
        if printer := sys.modules.get(f"{name}.printing.printer"):
            printer.Printer._global_settings.clear()


def pytest_sessionfinish(session, exitstatus):
    _SLOT_BATCH.release()


def pytest_addoption(parser):
    parser.addoption(
        "--sympy-suite-mode",
        choices=("guarded", "full"),
        default="guarded",
        help="upstream regression execution: guarded names or all tests in their files",
    )
    parser.addoption(
        "--reference-mode",
        choices=("live", "cached", "refresh"),
        default="cached",
        help="reference mode; committed answers are recomputed only in refresh mode (default: cached)",
    )
    parser.addoption(
        "--reference-cache-dir",
        default=None,
        help="reference-only cache directory (default: $BELA_REFERENCE_CACHE, "
        "or ~/.cache/bela/reference-cache, shared by all checkouts)",
    )
    parser.addoption(
        "--slow",
        action="store_true",
        help="include slow tests, including SymPy's @slow guard cases (just test-full)",
    )


def pytest_configure(config):
    if os.name == "nt" and not sys.flags.utf8_mode:
        # Tests read and write text files and pipes with the default encoding;
        # `just` exports PYTHONUTF8=1 (as the other platforms' UTF-8 locales).
        pytest.exit(
            "Windows needs UTF-8 mode: run through `just`, or set PYTHONUTF8=1",
            returncode=3,
        )
    # just/testing/test_python.py names the run when it prestarts the guards.
    from reference_cache import cache_directory

    config.option.reference_cache_dir = config.option.reference_cache_dir or str(
        cache_directory()
    )
    config._reference_run_id = getattr(config, "workerinput", {}).get(
        "reference_run_id",
        os.environ.get("BELA_REFERENCE_RUN_ID") or uuid.uuid4().hex,
    )
    import example_compare

    example_compare.SESSION = (
        ROOT / "target" / "test-metrics" / config._reference_run_id / "shared"
    )


@pytest.hookimpl(optionalhook=True)
def pytest_configure_node(node):
    node.workerinput["reference_run_id"] = node.config._reference_run_id


@pytest.fixture(scope="module")
def sympy_reference(request):
    from reference_cache import ReferenceCache, atomic_json, reference_identity
    from reference_engine import only_sympy

    cache = ReferenceCache(
        request.config.getoption("--reference-cache-dir"),
        request.config.getoption("--reference-mode"),
        reference_identity(request.module.__file__),
        only_sympy,
    )
    yield cache
    output = ROOT / "target" / "test-metrics" / request.config._reference_run_id
    atomic_json(output / f"events-{uuid.uuid4().hex}.json", cache.events)


@pytest.fixture(scope="session")
def stored_reference_store(request):
    from reference_engine import only_sympy
    from stored_reference import StoredReferences

    return StoredReferences(
        ROOT / "tests/py/references",
        request.config.getoption("--reference-mode"),
        ROOT
        / "target/test-metrics"
        / request.config._reference_run_id
        / "stored-refreshes",
        only_sympy,
    )


@pytest.fixture
def stored_sympy_reference(request, stored_reference_store):
    from functools import partial

    return partial(stored_reference_store.expected, test=request.node.nodeid)


def pytest_terminal_summary(terminalreporter):
    import json

    output = (
        ROOT / "target" / "test-metrics" / terminalreporter.config._reference_run_id
    )
    if not output.exists():
        return
    if (output / "upstream.json").exists():
        suite = json.loads((output / "upstream.json").read_text(encoding="utf-8"))
        terminalreporter.write_sep("-", f"upstream guard ({suite['mode']} execution)")
        terminalreporter.write_line(
            f"{suite['guarded_names']} guarded names; {suite['executed']} functions executed, "
            f"{suite['unguarded_executed']} unguarded"
        )
        if "startup_backend" in suite:
            terminalreporter.write_line(
                f"Guard startup: {suite['startup_backend']}; fresh isolated bela process per file."
            )
            stages = suite["startup_seconds_aggregate"]
            terminalreporter.write_line(
                "Aggregate startup: "
                + ", ".join(
                    f"{name.removesuffix('_seconds')}={seconds:.2f}s"
                    for name, seconds in stages.items()
                )
            )
        if "wall_seconds" in suite:
            terminalreporter.write_line(
                f"Entire guard batch: {suite['wall_seconds']:.2f}s wall across {suite['files']} files "
                "(pytest charges this shared fixture to its first test)."
            )
            terminalreporter.write_line(
                f"Aggregate child time: {suite['child_seconds_aggregate']:.2f}s; "
                f"reported test execution: {suite['test_seconds_aggregate']:.2f}s; "
                f"CPU-slot waiting: {suite['pool_wait_seconds_aggregate']:.2f}s "
                "(overlapping workers; do not add these to wall time)."
            )
        if suite.get("file_metrics"):
            terminalreporter.write_line(
                "Guard timeline: "
                + str((output / "upstream.json").relative_to(ROOT))
                + " (per-file queue, slot wait and execution spans)."
            )
        for node, page in suite.get("documented_failures", {}).items():
            terminalreporter.write_line(f"Matched documented failure: {node} ({page})")
        for file, reason in suite["fallbacks"].items():
            terminalreporter.write_line(f"Full-file fallback: {file}: {reason}")
    totals, counts, unstable = Counter(), Counter(), []
    for path in output.glob("events-*.json"):
        for event in json.loads(path.read_text(encoding="utf-8")):
            if event["engine"] == "unstable":
                unstable.append(event["case"])
                continue
            totals[event["engine"]] += event["seconds"]
            counts[event["engine"]] += 1
    if unstable:
        # A SymPy answer that differs between two fresh, differently seeded
        # states is not a reproducible oracle: it is never cached.
        terminalreporter.write_sep(
            "-", f"{len(unstable)} non-reproducible SymPy reference(s), not cached"
        )
        for case in sorted(map(json.dumps, unstable))[:30]:
            terminalreporter.write_line(case[:300])
        terminalreporter.write_line(
            "Both answers per case: "
            + str(Path(terminalreporter.config.getoption("--reference-cache-dir")))
            + "/unstable/"
        )
    if not counts:
        return
    terminalreporter.write_sep(
        "-", "reference pilot (aggregate worker time, not wall time)"
    )
    for engine in sorted(counts):
        terminalreporter.write_line(
            f"{engine}: {counts[engine]} calls, {totals[engine]:.3f}s"
        )
    terminalreporter.write_line(f"Per-case timings: {output.relative_to(ROOT)}")


class _Pool:
    @contextmanager
    def released(self):
        """Give this test's slot back while it waits on child processes
        that take slots of their own (the SymPy-suite guard)."""
        n = len(_HELD)
        while _HELD:
            _HELD.pop().release()
        try:
            yield
        finally:
            _HELD.extend(slots.take_unit() for _ in range(n))


@pytest.fixture(scope="session")
def cpu_pool():
    return _Pool()


@pytest.fixture(autouse=True, scope="module")
def _quantum_dagger_state(request):
    """``physics.quantum.dagger`` renames ``adjoint`` to ``Dagger``
    process-wide, in SymPy and in bela. A worker runs many files, but each
    file's cached SymPy references come from a process where only that
    file's imports happened: give a file using ``physics.quantum`` the
    renamed ``adjoint`` and every other file the plain one, in both."""
    bela_loaded = "sympy_bela.physics.quantum.dagger" in sys.modules
    sympy_loaded = "sympy.physics.quantum.dagger" in sys.modules
    if not (bela_loaded or sympy_loaded):
        yield
        return
    path = getattr(request.module, "__file__", None)
    try:
        uses_quantum = "physics.quantum" in Path(path).read_text()
    except (OSError, TypeError):
        uses_quantum = False
    # Either library may have imported quantum first. Normalize BOTH peers:
    # conditioning each mutation on its own earlier import leaves one named
    # Dagger and the other adjoint, depending on which worker ran which file.
    import sympy_bela._sympy_bela as _r
    from sympy_bela.sympy.functions.elementary.complexes import adjoint
    from sympy_bela.sympy.physics.quantum.dagger import Dagger

    _r._register_more({"adjoint": Dagger if uses_quantum else adjoint})
    from sympy_bela._physics_native import q_dagger_loaded

    q_dagger_loaded(uses_quantum)
    adjoint.__name__ = "Dagger" if uses_quantum else "adjoint"
    # A run that reads stored references never imports SymPy: leave it so.
    sp_complexes = sys.modules.get("sympy.functions.elementary.complexes")
    if sp_complexes is None:
        yield
        return
    sp_adjoint = sp_complexes.adjoint
    if uses_quantum:
        sp_adjoint.__name__ = "Dagger"
        sp_adjoint._sympyrepr = lambda a, b: f"Dagger({b._print(a.args[0])})"
    else:
        sp_adjoint.__name__ = "adjoint"
        if "_sympyrepr" in sp_adjoint.__dict__:
            del sp_adjoint._sympyrepr
    yield
