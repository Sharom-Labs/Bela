"""Included operation data follows the same owner during split and migration."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib

import pytest

sys.path.insert(0, str((Path(__file__).resolve().parents[4] / "just")))
layout = importlib.import_module("just.native._native_layout")
split = importlib.import_module("just.native.split_native")
migrate = importlib.import_module("just.native.native_split_migrate")


def test_split_paths_include_manifest_relative_asset(tmp_path, monkeypatch):
    src = tmp_path / "src"
    ops = src / "ops"
    ops.mkdir(parents=True)
    (src / "lib.rs").write_text("")
    (ops / "printer.rs").write_text(
        'include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ops/names.txt"));'
    )
    (ops / "names.txt").write_text("sin\ncos\n")
    monkeypatch.setattr(split, "SRC", src)
    paths = split.path_map({"crates": {"bela-native-codegen": ["printer"]}})
    assert paths["crates/bela-native/src/ops/names.txt"] == (
        "crates/bela-native-codegen/src/ops/names.txt"
    )


def test_migrate_included_asset_uses_consumer_not_fallback(tmp_path, monkeypatch):
    monkeypatch.setattr(layout, "CRATES", tmp_path / "crates")
    monkeypatch.setattr(migrate, "ROOT", tmp_path)
    crates = [
        layout.OpCrate("bela-native-base", role="base"),
        layout.OpCrate("bela-native-codegen", ["printing"]),
        layout.OpCrate("bela-native-misc", ["*"]),
    ]
    ops = crates[1].ops_dir
    ops.mkdir(parents=True)
    (ops / "printer.rs").write_text('include_str!("names.txt");')
    assert migrate.destination("ops/names.txt", crates, {}) == (
        "crates/bela-native-codegen/src/ops/names.txt"
    )


@pytest.mark.parametrize("shared", [False, True])
def test_asset_owner_fails_closed_without_unique_consumer(tmp_path, shared):
    first = tmp_path / "first.rs"
    second = tmp_path / "second.rs"
    first.write_text('include_str!("names.txt");' if shared else "")
    second.write_text('include_str!("names.txt");' if shared else "")
    with pytest.raises(ValueError, match="needs one owning crate"):
        layout.asset_owner(
            tmp_path / "names.txt", {"first": [first], "second": [second]}
        )
