"""Generated module discovery must not hide operation sources from formatting."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib

sys.path.insert(0, str((Path(__file__).resolve().parents[4] / "just")))
formatter = importlib.import_module("just.build_tools.fmt_rust")


def test_format_commands_cover_routed_sources_in_bounded_batches(tmp_path):
    manifest = tmp_path / "crates/bela-native/op_crates.toml"
    manifest.parent.mkdir(parents=True)
    manifest.write_text(
        '[[crate]]\nname = "bela-native-base"\nrole = "base"\n'
        '[[crate]]\nname = "bela-native-calculus"\nmodules = ["calculus", "*"]\n'
    )
    expected = set()
    for crate in ("bela-native-base", "bela-native-calculus"):
        folder = tmp_path / "crates" / crate / "src/ops/nested"
        folder.mkdir(parents=True)
        for index in range(130):
            path = folder / f"op{index}.rs"
            path.write_text("pub fn operation() {}\n")
            expected.add(path.relative_to(tmp_path).as_posix())
    commands = formatter.commands(True, tmp_path)
    assert commands[0] == ["cargo", "fmt", "--all", "--check"]
    files = [arg for cmd in commands[1:] for arg in cmd if arg.endswith(".rs")]
    assert len(files) == len(expected)
    assert set(files) == expected
    for command in commands[1:]:
        assert command[:6] == [
            "rustfmt",
            "--edition",
            "2024",
            "--config",
            "skip_children=true",
            "--check",
        ]
        assert len(command[6:]) <= 128


def test_format_commands_keep_unsplit_layout_supported(tmp_path):
    folder = tmp_path / "crates/bela-native/src/ops"
    folder.mkdir(parents=True)
    (folder / "sample.rs").write_text("pub fn operation() {}\n")
    commands = formatter.commands(root=tmp_path)
    assert commands[0] == ["cargo", "fmt", "--all"]
    assert commands[1][-1] == "crates/bela-native/src/ops/sample.rs"
    assert all("--check" not in command for command in commands)
