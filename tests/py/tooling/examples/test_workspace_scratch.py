"""Example source copies stay inside the worktree and are removed after use."""

import sys
from pathlib import Path
from types import ModuleType

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))

from just.examples import _example_runner as runner
from just.runtime import workspace_tmp


@pytest.mark.parametrize("kind", ["script", "marimo"])
def test_source_copy_is_workspace_local_and_cleaned(tmp_path, monkeypatch, kind):
    root = tmp_path / "worktree"
    root.mkdir()
    unrelated_tmp = tmp_path / "system-tmp"
    unrelated_tmp.mkdir()
    monkeypatch.setenv("TMPDIR", str(unrelated_tmp))
    monkeypatch.setattr(workspace_tmp, "ROOT", root)
    monkeypatch.setitem(sys.modules, "marimo", ModuleType("marimo"))
    source = tmp_path / "sensitive.py"
    source.write_text(
        "print(__file__)\n"
        "class App:\n"
        "    def run(self): return [], {}\n"
        "app = App()\n",
        encoding="utf-8",
    )
    records = runner.RUNNERS[kind](source, "sympy_bela")
    assert records[0]["error"] is None
    staged = Path(records[0]["events"][0][1].strip())
    assert staged.is_relative_to(root / "target" / "tool-tmp")
    assert staged.name == source.name
    assert not staged.parent.exists()
    assert not list(unrelated_tmp.iterdir())
