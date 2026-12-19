"""Frozen pre-split data and automatic collection; new entries need no manifest edits."""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import hashlib
import importlib
import importlib.util
import json

import pytest

ROOT = Path(__file__).resolve().parents[4]
JUST = ROOT / "just"


def test_existing_correction_outcomes_are_unchanged(monkeypatch):
    monkeypatch.syspath_prepend(str(JUST))
    monkeypatch.syspath_prepend(str(ROOT / "tests/py"))
    import _native_reference_corrections as native
    from support import verified_sympy_bugs as verified

    baseline = json.loads(
        (
            Path(__file__).resolve().parents[4]
            / "tests/py/tooling/data/correction_table_hashes.json"
        ).read_text()
    )
    for name, record in baseline.items():
        table = (
            native.CORRECTIONS if name == "native_outcomes" else getattr(verified, name)
        )
        rows = {
            repr(k): repr(v[:2] if name == "native_outcomes" else v)
            for k, v in table.items()
        }
        frozen = [(key, rows[key]) for key in record["keys"]]
        digest = hashlib.sha256(
            json.dumps(frozen, separators=(",", ":")).encode()
        ).hexdigest()
        assert digest == record["sha256"], name


def load_fixture(package: Path, monkeypatch):
    name = "_correction_collection_fixture"
    for old in list(sys.modules):
        if old == name or old.startswith(name + "."):
            monkeypatch.delitem(sys.modules, old)
    spec = importlib.util.spec_from_file_location(name, package / "__init__.py")
    module = importlib.util.module_from_spec(spec)
    monkeypatch.setitem(sys.modules, name, module)
    spec.loader.exec_module(module)
    return module


@pytest.mark.parametrize("verified", [False, True])
def test_new_area_files_collect_automatically_and_duplicates_fail(
    tmp_path, monkeypatch, verified
):
    original = ROOT / (
        "tests/py/support/verified_sympy_bugs"
        if verified
        else "just/_native_reference_corrections"
    )
    package = tmp_path / "corrections"
    package.mkdir()
    (package / "__init__.py").write_text((original / "__init__.py").read_text())
    if verified:
        (package / "_api.py").write_text(
            "corrected = corrected_srepr = corrected_weyl_matrix = replaced = _digest = _kept_piece = None\n"
        )
        # The package also re-exports this area's reviewed helper. Model that
        # dependency without importing the real area's mathematical fixtures.
        (package / "liealgebras.py").write_text(
            "def corrected_g2_element_order(): return 'area-helper'\n"
        )
    (package / "alpha.py").write_text(
        "CORRECTIONS = {'alpha': ('wrong', 'right', 'proof')}\n"
    )
    loaded = load_fixture(package, monkeypatch)
    assert loaded.CORRECTIONS == {"alpha": ("wrong", "right", "proof")}
    if verified:
        assert loaded.corrected_g2_element_order() == "area-helper"
    (package / "beta.py").write_text(
        "CORRECTIONS = {'beta': ('old', 'new', 'proof')}\n"
    )
    importlib.invalidate_caches()
    assert set(load_fixture(package, monkeypatch).CORRECTIONS) == {"alpha", "beta"}
    (package / "duplicate.py").write_text(
        "CORRECTIONS = {'alpha': ('wrong', 'right', 'proof')}\n"
    )
    importlib.invalidate_caches()
    with pytest.raises(ValueError, match="duplicate"):
        load_fixture(package, monkeypatch)


def test_native_lookup_remains_fail_closed(monkeypatch):
    monkeypatch.syspath_prepend(str(JUST))
    import _native_reference_corrections as native

    key = ("fixture", repr((1,)), repr({}))
    monkeypatch.setitem(native.CORRECTIONS, key, (("wrong",), ("right",), "proof"))
    assert native.corrected_reference("fixture", (1,), {}, ("wrong",)) == ("right",)
    with pytest.raises(AssertionError, match="reference correction changed"):
        native.corrected_reference("fixture", (1,), {}, ("unexpected reference",))
    assert native.corrected_reference("unregistered", (), {}, ("same",)) == ("same",)


def test_area_coverage_appends_without_touching_legacy(tmp_path, monkeypatch):
    monkeypatch.syspath_prepend(str(JUST))
    from just.coverage import _coverage_files as coverage

    legacy = tmp_path / "tests/native_coverage.txt"
    legacy.parent.mkdir()
    legacy.write_text("# historical\nsympy.core.old\n")
    before = legacy.read_bytes()
    coverage.append(
        tmp_path, ["sympy.codegen.new", "sympy.physics.quantum.new", "sympy.core.old"]
    )
    coverage.append(tmp_path, ["sympy.codegen.new"])
    assert legacy.read_bytes() == before
    assert (
        tmp_path / "tests/native_coverage/codegen.txt"
    ).read_text() == "sympy.codegen.new\n"
    assert (
        tmp_path / "tests/native_coverage/physics_quantum.txt"
    ).read_text() == "sympy.physics.quantum.new\n"
    assert set(coverage.listed(tmp_path)) == {
        "sympy.core.old",
        "sympy.codegen.new",
        "sympy.physics.quantum.new",
    }
