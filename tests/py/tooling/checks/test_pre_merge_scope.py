"""Pending upstream merges must not relabel upstream files as lane edits."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


from types import SimpleNamespace

import pytest


@pytest.mark.parametrize("mode", ["main", "other", "none"])
def test_changed_scope_preserves_local_and_conflict_resolution_edits(
    monkeypatch, tmp_path, mode
):
    monkeypatch.syspath_prepend(str((Path(__file__).resolve().parents[4] / "just")))
    from just.checks import pre_merge

    monkeypatch.setattr(pre_merge, "ROOT", tmp_path)
    for name in ["own.rs", "resolution.rs", "upstream.rs", "committed.rs", "new.rs"]:
        (tmp_path / name).write_text("// fixture\n")
    (tmp_path / "notes.md").write_text("fixture\n")
    responses = {
        ("rev-parse", "-q", "--verify", "MERGE_HEAD"): (
            "" if mode == "none" else "incoming"
        ),
        ("merge-base", "incoming", "main"): "incoming" if mode == "main" else "older",
        ("merge-base", "HEAD", "main"): "base",
        ("diff", "--name-only", "incoming"): "own.rs\nresolution.rs",
        ("diff", "--name-only", "base"): "committed.rs",
        ("diff", "--name-only", "HEAD"): "own.rs\nupstream.rs",
        ("ls-files", "--others", "--exclude-standard"): "new.rs\nnotes.md\nmissing.rs",
    }
    calls = []

    def run(command, **kwargs):
        assert kwargs["cwd"] == tmp_path
        key = tuple(command[1:])
        calls.append(key)
        return SimpleNamespace(stdout=responses[key])

    monkeypatch.setattr(pre_merge.subprocess, "run", run)
    if mode == "main":
        assert pre_merge.changed(".rs") == ["new.rs", "own.rs", "resolution.rs"]
        assert ("diff", "--name-only", "HEAD") not in calls
    else:
        assert pre_merge.changed(".rs") == [
            "committed.rs",
            "new.rs",
            "own.rs",
            "upstream.rs",
        ]
