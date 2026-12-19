"""just/architecture/core_peel.py: source-only peels into new and existing crates."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[5]))
sys.path.insert(0, str(Path(__file__).resolve().parents[5] / "just"))


import runpy

import pytest

ROOT = Path(__file__).resolve().parents[5]
TOOL = runpy.run_path(str(ROOT / "just" / "architecture/core_peel.py"))

# The script has two copies of the append-missing-lines merge: one for a
# second peel into a crate, one for residual peels.
MERGES = {
    "second_peel": lambda path, lines: TOOL["extend_generated_lines"](path, lines),
    "residual": lambda path, lines: TOOL["write_generated_lines"](path, lines, True),
}


@pytest.mark.parametrize("merge", MERGES)
def test_existing_prelude_is_extended_idempotently(tmp_path, merge):
    path = tmp_path / "prelude.rs"
    original = "//! Traits.\n\n#![allow(unused_imports)]\n\npub use crate::types::TypesContext;\n"
    path.write_text(original)
    new = "pub use crate::cse_diff::CseDiffContext;"
    lines = ["//! Traits.", "", "#![allow(unused_imports)]", new]
    if merge == "second_peel":
        lines.append(new)  # this copy also drops repeats within one peel
    MERGES[merge](path, lines)
    expected = original + new + "\n"
    assert path.read_text() == expected
    MERGES[merge](path, lines)
    assert path.read_text() == expected


@pytest.mark.parametrize("merge", MERGES)
def test_existing_method_manifest_keeps_old_methods(tmp_path, merge):
    path = tmp_path / "context_methods.txt"
    original = "token_new\tTokenContext\tpub\n"
    path.write_text(original)
    MERGES[merge](path, ["forward_jacobian_cse\tCseDiffContext\tpub"])
    assert path.read_text() == original + "forward_jacobian_cse\tCseDiffContext\tpub\n"


def test_new_owner_still_gets_a_complete_file(tmp_path):
    path = tmp_path / "prelude.rs"
    TOOL["write_generated_lines"](path, ["//! Traits.", "", "pub use crate::X;"], False)
    assert path.read_text() == "//! Traits.\n\npub use crate::X;\n"


def test_fix_never_imports_owner_into_inline_kernel_tests(tmp_path, monkeypatch):
    import json
    from types import SimpleNamespace

    fix = TOOL["fix"]
    env = fix.__globals__
    source = tmp_path / "crates/bela-core/src/helper.rs"
    source.parent.mkdir(parents=True)
    original = (
        "#[cfg(test)]\nmod tests {\n    fn example() { ctx.moved_method(); }\n}\n"
    )
    source.write_text(original)
    manifest = source.parent.parent / "Cargo.toml"
    manifest.write_text('[package]\nname = "bela-core"\n')
    peel = TOOL["PEELS"]["function_payloads"]
    monkeypatch.setitem(env, "ROOT", tmp_path)
    monkeypatch.setitem(env, "CRATES", tmp_path / "crates")
    monkeypatch.setitem(env, "PEELS", {"test": peel})
    monkeypatch.setitem(env, "moved_methods", lambda _: {"moved_method"})
    monkeypatch.setitem(env, "private_methods", lambda _: [])
    span = {
        "file_name": "crates/bela-core/src/helper.rs",
        "line_start": 3,
        "is_primary": True,
    }
    diagnostic = {
        "level": "error",
        "message": "no method named `moved_method`",
        "code": {"code": "E0599"},
        "spans": [span],
        "children": [],
    }
    monkeypatch.setattr(
        env["subprocess"],
        "run",
        lambda *a, **k: SimpleNamespace(
            returncode=1,
            stdout=json.dumps({"message": diagnostic}, separators=(",", ":")),
            stderr="",
        ),
    )
    fix([peel], ["bela-core"])
    assert source.read_text() == original
    assert "bela-special" not in manifest.read_text()


def test_use_is_inserted_after_multiline_inner_attributes():
    original = "//! Module.\n\n#![allow(\n    clippy::type_complexity,\n    clippy::too_many_arguments\n)]\n\nfn example() {}\n"
    result = TOOL["add_use"](original, "use crate::prelude::*;")
    assert result == original.replace(")]\n", ")]\nuse crate::prelude::*;\n", 1)


def test_production_import_dependency_is_not_satisfied_by_dev_dependency(tmp_path):
    manifest = tmp_path / "Cargo.toml"
    manifest.write_text(
        "[dependencies]\nbela-core.workspace = true\n\n"
        "[dev-dependencies]\nbela-special.workspace = true\n"
    )
    assert TOOL["add_dependency"](manifest, "bela-special")
    assert (
        manifest.read_text().split("[dev-dependencies]")[0].count("bela-special") == 1
    )
    assert not TOOL["add_dependency"](manifest, "bela-special")
