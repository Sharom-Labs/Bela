"""Focused lint must reject new and unmapped diagnostics, not baseline debt."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util

SPEC = importlib.util.spec_from_file_location(
    "ph5_lint", (Path(__file__).resolve().parents[4] / "just/architecture/ph5_lint.py")
)
lint = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(lint)


def diagnostic(line, level="warning"):
    return {
        "level": level,
        "message": "probe",
        "spans": [
            {
                "file_name": __file__,
                "line_start": line,
                "line_end": line,
                "is_primary": True,
            }
        ],
    }


def test_changed_hunks_and_deletions():
    assert lint.changed_lines(
        "+++ b/crates/a.rs\n@@ -1 +2,2 @@\n+++ /dev/null\n@@ -1 +0,0 @@"
    ) == {"crates/a.rs": {2, 3}}


def test_only_proven_unchanged_lines_are_inherited(monkeypatch):
    monkeypatch.setattr(lint, "source_location", lambda _, line: ("crates/a.rs", line))
    new, old = lint.audit([diagnostic(2), diagnostic(4)], {"crates/a.rs": {2}})
    assert len(new) == len(old) == 1
    assert new[0]["locations"] == [("crates/a.rs", 2)]


def test_unmapped_and_compiler_errors_fail(monkeypatch):
    monkeypatch.setattr(lint, "source_location", lambda *_: None)
    assert len(lint.audit([diagnostic(2)], {})[0]) == 1
    monkeypatch.setattr(lint, "source_location", lambda *_: ("crates/old.rs", 1))
    assert len(lint.audit([diagnostic(2, "error")], {})[0]) == 1


def test_generated_line_mapping_tracks_injected_imports(tmp_path, monkeypatch):
    monkeypatch.setattr(lint, "ROOT", tmp_path)
    source = tmp_path / "crates/bela-native-base/src/ops/probe.rs"
    source.parent.mkdir(parents=True)
    source.write_text("fn probe() {\n    work();\n}\n")
    generated = (
        tmp_path / "target/pydev/build/bela-native-base-abc123/out/ops_source/probe.rs"
    )
    generated.parent.mkdir(parents=True)
    generated.write_text("use injected::Trait;\nfn probe() {\n    work();\n}\n")
    assert lint.source_location(str(generated), 3) == (
        "crates/bela-native-base/src/ops/probe.rs",
        2,
    )
    assert lint.source_location(str(generated), 1) == (
        "crates/bela-native-base/src/ops/probe.rs",
        None,
    )
