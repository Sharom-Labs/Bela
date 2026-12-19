from types import SimpleNamespace

from just.testing.pytest_slow import (
    CHANGED,
    NODES,
    pytest_collection_modifyitems,
    slow_files_for_changes,
)


def run_selection(tmp_path, *, args=(), nightly=False):
    deferred = []
    config = SimpleNamespace(
        args=args,
        rootpath=tmp_path,
        invocation_params=SimpleNamespace(dir=tmp_path),
        getoption=lambda *a, **kw: nightly,
        hook=SimpleNamespace(pytest_deselected=lambda *, items: deferred.extend(items)),
    )

    def item(nodeid, slow):
        return SimpleNamespace(nodeid=nodeid, get_closest_marker=lambda _: slow or None)

    items = [
        item("a.py::test_one", False),
        item("a.py::test_slow[1]", True),
        item("b.py::test_slow", True),
    ]
    pytest_collection_modifyitems(config, items)
    return [item.nodeid for item in items], [item.nodeid for item in deferred]


def test_regular_and_nightly_selection(tmp_path, monkeypatch):
    monkeypatch.delenv("BELA_GATE_RUN_DIR", raising=False)
    assert run_selection(tmp_path) == (
        ["a.py::test_one"],
        ["a.py::test_slow[1]", "b.py::test_slow"],
    )
    assert run_selection(tmp_path, nightly=True) == (
        ["a.py::test_one", "a.py::test_slow[1]", "b.py::test_slow"],
        [],
    )


def test_explicit_node_selection(tmp_path, monkeypatch):
    monkeypatch.delenv("BELA_GATE_RUN_DIR", raising=False)
    requested = str(tmp_path / "a.py") + "::test_slow"
    assert run_selection(tmp_path, args=[requested]) == (
        ["a.py::test_one", "a.py::test_slow[1]"],
        ["b.py::test_slow"],
    )


def test_scoped_gate_includes_slow_tests_in_changed_test_files(tmp_path, monkeypatch):
    (tmp_path / CHANGED).write_text('["b.py"]\n', encoding="utf-8")
    monkeypatch.setenv("BELA_GATE_RUN_DIR", str(tmp_path))
    assert run_selection(tmp_path) == (
        ["a.py::test_one", "b.py::test_slow"],
        ["a.py::test_slow[1]"],
    )


def test_assumption_oracle_runs_on_related_edits():
    oracle = "tests/py/assumptions/test_native_order_oracle.py"
    assert oracle in slow_files_for_changes(
        {"crates/bela-assumptions-checked/testdata/native_order.json"}
    )
    assert oracle in slow_files_for_changes(
        {"crates/bela-assumptions-checked/testdata/native_order_dialect.json"}
    )
    assert oracle in slow_files_for_changes({"tests/py/support/reference_cache.py"})
    assert oracle not in slow_files_for_changes(
        {"python/sympy_bela/assumptions/ask.py"}
    )
    assert oracle in slow_files_for_changes({"uv.lock"})
    assert oracle not in slow_files_for_changes({"crates/bela-polys/src/lib.rs"})


def test_print_corpus_edits_schedule_the_full_parity_witness():
    witness = "tests/py/printing/test_print_parity.py"
    assert witness in slow_files_for_changes(
        {"tests/py/printing/print_parity_corpus.txt"}
    )
    assert witness in slow_files_for_changes({"just/coverage/print_parity.py"})
    assert witness not in slow_files_for_changes(
        {"tests/py/printing/test_code_printers.py"}
    )


def test_nightly_runner_edits_schedule_the_real_shard_witness():
    witness = "tests/py/tooling/testing/test_nightly_runner.py"
    assert witness in slow_files_for_changes({"just/testing/nightly.py"})
    assert witness in slow_files_for_changes({"just/gate/nightly_inventory.py"})


def test_scoped_schedule_forces_only_the_named_node(tmp_path, monkeypatch):
    (tmp_path / NODES).write_text('["a.py::test_slow[1]"]', encoding="utf-8")
    monkeypatch.setenv("BELA_GATE_RUN_DIR", str(tmp_path))
    assert run_selection(tmp_path) == (
        ["a.py::test_one", "a.py::test_slow[1]"],
        ["b.py::test_slow"],
    )
