"""Offline named-character generation refuses unreviewed reference bytes."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import subprocess


def test_named_character_generator_rejects_changed_reference_data(tmp_path):
    source = tmp_path / "parsing" / "mathematica_named_characters.py"
    source.parent.mkdir()
    source.write_text('mathematica_named_characters = {"Alpha": "wrong"}\n')
    script = (
        Path(__file__).resolve().parents[4]
        / "just/generators/gen_mathematica_named_characters.py"
    )
    result = subprocess.run(
        [sys.executable, str(script), "--upstream", str(tmp_path), "--check"],
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode != 0
    assert "Unreviewed upstream named-character data drift" in result.stderr
