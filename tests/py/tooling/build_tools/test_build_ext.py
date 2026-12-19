"""`just build-ext` waits for the build lock only when a rebuild is needed."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
import subprocess

import pytest

ROOT = Path(__file__).resolve().parents[4]


@pytest.fixture
def build_ext(tmp_path):
    spec = importlib.util.spec_from_file_location(
        "build_ext", ROOT / "just" / "build_tools/build_ext.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.ROOT = tmp_path
    binary = tmp_path / "python" / "sympy_bela" / f"_sympy_bela{module.EXTENSION_SUFFIXES[0]}"
    binary.parent.mkdir(parents=True)
    binary.touch()
    return module


def fake_run(calls, check_code):
    def run(command, **kwargs):
        calls.append(command)
        code = check_code if command[:3] == ["uv", "sync", "--check"] else 0
        return subprocess.CompletedProcess(command, code)

    return run


def test_current_environment_skips_the_build_lock(build_ext, monkeypatch, capsys):
    calls = []
    monkeypatch.setattr(build_ext.subprocess, "run", fake_run(calls, 0))
    assert build_ext.main() == 0
    assert calls == [["uv", "sync", "--check"]]
    assert "up to date" in capsys.readouterr().out


def test_stale_environment_syncs_under_the_build_lock(build_ext, monkeypatch):
    calls = []
    monkeypatch.setattr(build_ext.subprocess, "run", fake_run(calls, 1))
    assert build_ext.main() == 0
    assert calls[0] == ["uv", "sync", "--check"]
    sync = calls[1]
    assert sync[1].endswith("slots.py") and sync[2:] == ["--build", "--", "uv", "sync"]


def test_missing_editable_binary_forces_reinstall_even_with_current_metadata(
    build_ext, monkeypatch
):
    for binary in (build_ext.ROOT / "python" / "sympy_bela").iterdir():
        binary.unlink()
    calls = []
    monkeypatch.setattr(build_ext.subprocess, "run", fake_run(calls, 0))
    assert build_ext.main() == 0
    assert calls[0] == ["uv", "sync", "--check"]
    assert calls[1][2:] == [
        "--build",
        "--",
        "uv",
        "sync",
        "--reinstall-package",
        "sympy_bela",
    ]


def test_nightly_defers_prune_after_a_successful_extension_rebuild(
    build_ext, monkeypatch
):
    calls = []
    monkeypatch.setitem(build_ext.ENV, "BELA_DEFER_INCREMENTAL_PRUNE", "1")
    monkeypatch.setattr(build_ext.subprocess, "run", fake_run(calls, 1))
    assert build_ext.main() == 0
    assert len(calls) == 2
    assert calls[1][-2:] == ["uv", "sync"]
