"""Nextest must honor the actual slot grant, including reduced fair shares."""

import runpy
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parents[3] / "just/testing/test_rust_fast.py"


@pytest.mark.parametrize("grant", [1, 2, 4])
def test_nextest_uses_actual_grant(monkeypatch, grant):
    runner = runpy.run_path(str(SCRIPT))
    monkeypatch.setenv("BELA_SLOTS", str(grant))
    monkeypatch.setenv("BELA_TEST_OWNERS", "0")
    commands = []
    monkeypatch.setattr(
        "subprocess.call", lambda command, *, env: commands.append(command) or 7
    )
    assert runner["main"]() == 7
    assert commands == [
        [
            "cargo",
            "nextest",
            "run",
            "--workspace",
            "--no-fail-fast",
            "--test-threads",
            str(grant),
        ]
    ]


def test_nextest_keeps_package_scope(monkeypatch):
    runner = runpy.run_path(str(SCRIPT))
    monkeypatch.setenv("BELA_SLOTS", "1")
    monkeypatch.setenv("BELA_TEST_OWNERS", "0")
    commands = []
    monkeypatch.setattr(
        "subprocess.call", lambda command, *, env: commands.append(command) or 0
    )
    scope = ["-p", "bela-rubi", "-p", "bela-wolfram"]
    assert runner["main"](scope) == 0
    assert commands == [
        ["cargo", "nextest", "run"] + scope + ["--no-fail-fast", "--test-threads", "1"]
    ]


def test_nextest_requires_a_slot_grant(monkeypatch):
    runner = runpy.run_path(str(SCRIPT))
    monkeypatch.delenv("BELA_SLOTS", raising=False)
    with pytest.raises(KeyError, match="BELA_SLOTS"):
        runner["main"]()
