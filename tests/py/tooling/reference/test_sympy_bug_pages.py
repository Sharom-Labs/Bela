"""Stable bug filenames, generated index, and preserved historical fragments."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib
import json
import re

import pytest

ROOT = Path(__file__).resolve().parents[4]


@pytest.fixture
def bugs(monkeypatch):
    monkeypatch.syspath_prepend(str(ROOT / "just"))
    return importlib.import_module("just.reference.sympy_bugs")


def test_real_index_and_every_legacy_target(bugs):
    bugs.generate(check=True)
    directory = ROOT / "docs/known-differences"
    redirects = json.loads((directory / "legacy-anchors.json").read_text())
    index = (ROOT / "docs/known-differences-index.md").read_text()
    assert redirects
    anchors = re.findall(r'id="([^"]+)"', index)
    assert len(anchors) == len(set(anchors)), "bug index has duplicate HTML anchors"
    for anchor, page in redirects.items():
        assert f'id="{anchor}"' in index
        assert (directory / f"{page}.md").is_file()
    for page in directory.glob("*.md"):
        assert not re.match(r"# \d+\.", page.read_text())


def test_new_bug_has_stable_name_no_renumbering(tmp_path, bugs):
    directory = tmp_path / "docs/known-differences"
    directory.mkdir(parents=True)
    (directory / "index-intro.txt").write_text("# Bugs\n")
    (directory / "legacy-anchors.json").write_text("{}\n")
    first = bugs.add_bug(
        "mechanics-smart-substitution-int", "Smart substitution", "Proof", root=tmp_path
    )
    before = first.read_bytes()
    bugs.add_bug("algebra-identity", "Identity", "Independent evidence", root=tmp_path)
    assert first.read_bytes() == before
    bugs.generate(tmp_path, check=True)
    with pytest.raises(FileExistsError):
        bugs.add_bug("algebra-identity", root=tmp_path)
    with pytest.raises(ValueError, match="stable"):
        bugs.add_bug("29", root=tmp_path)
    (tmp_path / "docs/known-differences-index.md").write_text("stale")
    with pytest.raises(ValueError, match="stale"):
        bugs.generate(tmp_path, check=True)


def test_recipe_preserves_title_and_evidence_path(tmp_path):
    import shutil
    import subprocess

    just = shutil.which("just")
    if just is None or shutil.which("uv") is None:
        pytest.skip("recipe integration requires just and uv")
    shutil.copy(ROOT / "justfile", tmp_path)
    script = tmp_path / "just/reference/sympy_bugs.py"
    script.parent.mkdir(parents=True)
    shutil.copy(ROOT / script.relative_to(tmp_path), script)
    directory = tmp_path / "docs/known-differences"
    directory.mkdir(parents=True)
    (directory / "index-intro.txt").write_text("# Bugs\n")
    (directory / "legacy-anchors.json").write_text("{}\n")
    evidence = tmp_path / "pinned witness.md"
    evidence.write_text("Evidence.\n")
    subprocess.run(
        [
            just,
            "add-known-difference",
            "new-witness",
            "A pinned witness",
            str(evidence),
        ],
        cwd=tmp_path,
        check=True,
    )
    assert (
        directory / "new-witness.md"
    ).read_text() == "# A pinned witness\n\nEvidence.\n"
