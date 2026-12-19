"""Package promotion must preserve historical native-case group identities."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[5]))
sys.path.insert(0, str(Path(__file__).resolve().parents[5] / "just"))


import importlib


def test_promoted_catalog_group(tmp_path, monkeypatch):
    monkeypatch.syspath_prepend(str((Path(__file__).resolve().parents[5] / "just")))
    from just.native._native_cases import load_groups

    root = tmp_path / "catalog_fixture"
    root.mkdir()
    (root / "__init__.py").write_text("")
    flat = root / "physics.py"
    source = "CASES = [('old', 'unchanged')]\n"
    flat.write_text(source)
    monkeypatch.syspath_prepend(str(tmp_path))
    assert load_groups(root, "catalog_fixture") == {"physics": [("old", "unchanged")]}
    flat.unlink()
    (root / "physics").mkdir()
    (root / "physics/__init__.py").write_text(source)
    (root / "physics/new.py").write_text("CASES = [('new', 'added')]\n")
    monkeypatch.delitem(sys.modules, "catalog_fixture.physics")
    importlib.invalidate_caches()
    assert load_groups(root, "catalog_fixture") == {
        "physics": [("old", "unchanged")],
        "physics/new": [("new", "added")],
    }
    for key in tuple(sys.modules):
        if key == "catalog_fixture" or key.startswith("catalog_fixture."):
            monkeypatch.delitem(sys.modules, key)
