"""Run expensive cases at night, on explicit request, or when their file changes."""

import json
import os
from pathlib import Path

CHANGED = "python-slow-files.json"
LISTED_PATH = "tests/py/slow_tests.txt"
TOOLING = "tests/py/tooling/testing/test_pytest_slow.py"
NODES = "python-slow-nodes.json"
LISTED = Path(__file__).resolve().parents[2] / LISTED_PATH


def parse_list(text):
    return frozenset(
        line for line in text.splitlines() if line and not line.startswith("#")
    )


def listed_slow():
    """Node IDs of tests deferred as slow by list rather than by decorator."""
    try:
        return parse_list(LISTED.read_text(encoding="utf-8"))
    except FileNotFoundError:
        return frozenset()


# Bulk replays still run when their own harness or input data changes. Ordinary
# kernel edits keep fast direct witnesses and leave these runs to the full tier.
RELATED = {
    "tests/py/assumptions/test_native_order_oracle.py": (
        # The expensive witness runs only pinned SymPy on the fixture. The
        # fast bela dialect check in the same file stays in the gate.
        "crates/bela-assumptions-checked/testdata/native_order.json",
        "crates/bela-assumptions-checked/testdata/native_order_dialect.json",
        "tests/py/support/reference_cache.py",
        "uv.lock",
    ),
    "tests/py/guards/test_hunt_replay.py": (
        "just/fuzzing/hunt_guard/",
        "tests/py/guards/data/hunt/",
    ),
    "tests/py/tooling/corpora/test_simp_audit.py": ("just/simp_audit.py",),
    "tests/py/tooling/docs/test_site_examples.py": (
        "docs/site/pages/",
        "docs/site/zensical.toml",
    ),
    "tests/py/tooling/benchmarks/cas_suite/test_ode_verifier_mutations.py": (
        "just/benchmarks/cas_suite/ode_mutations.py",
        "just/benchmarks/cas_suite/ode_verify.py",
    ),
    "tests/py/printing/test_print_parity.py": (
        "just/coverage/print_parity.py",
        "tests/py/printing/print_parity_corpus.txt",
        "tests/py/printing/print_parity_known.txt",
    ),
    "tests/py/tooling/testing/test_nightly_runner.py": (
        "just/testing/nightly.py",
        "just/gate/nightly_inventory.py",
    ),
    "tests/py/tooling/testing/test_hard_timeout.py": (
        "just/testing/pytest_hard_timeout.py",
        "just/testing/pytest_scheduler.py",
        "just/testing/test_python.py",
    ),
}


def slow_files_for_changes(paths):
    paths = set(paths)
    direct = {p for p in paths if p.startswith("tests/py/") and p.endswith(".py")}
    related = {
        test
        for test, inputs in RELATED.items()
        if any(
            p == source or (source.endswith("/") and p.startswith(source))
            for p in paths
            for source in inputs
        )
    }
    return direct | related


def pytest_configure(config):
    config.addinivalue_line("markers", "slow: excluded from ordinary test batches")


def explicit_nodes(config):
    for arg in config.args:
        path, sep, node = arg.partition("::")
        if not sep:
            continue
        path = (config.invocation_params.dir / path).resolve()
        if path.is_relative_to(config.rootpath):
            yield f"{path.relative_to(config.rootpath).as_posix()}::{node}"


def scoped_slow_files(env, filename=CHANGED):
    if run_dir := env.get("BELA_GATE_RUN_DIR"):
        manifest = Path(run_dir) / filename
        if manifest.is_file():
            return set(json.loads(manifest.read_text(encoding="utf-8")))
    return set()


def pytest_collection_modifyitems(config, items):
    if config.getoption("--slow", default=False):
        return
    listed = listed_slow()
    for item in items:
        if item.nodeid in listed:
            item.add_marker("slow")
    changed = scoped_slow_files(os.environ)
    requested = tuple(explicit_nodes(config))
    required = scoped_slow_files(os.environ, NODES)
    kept, deferred = [], []
    for item in items:
        file = item.nodeid.partition("::")[0]
        if (
            item.get_closest_marker("slow") is None
            or file in changed
            or item.nodeid in required
            or any(
                item.nodeid == node or item.nodeid.startswith((node + "::", node + "["))
                for node in requested
            )
        ):
            kept.append(item)
        else:
            deferred.append(item)
    if deferred:
        config.hook.pytest_deselected(items=deferred)
        items[:] = kept
