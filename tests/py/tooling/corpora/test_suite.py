"""Tiered runner and archive recovery without a network or a corpus build."""

import sys
from contextlib import nullcontext
from datetime import date, timedelta
from pathlib import Path

import pytest

from just.corpora import pinned, suite


def test_fixed_and_rotation_do_not_implicitly_select_full_corpus():
    ids = {str(i): {} for i in range(16)}
    fixed, required = ["1", "2", "3"], ["1", "4"]
    assert suite.select(ids, fixed, required) == ["1", "4", "2", "3"]
    assert suite.select(ids, fixed, required, sample=1) == ["1", "4"]
    day = date(2026, 12, 3)
    slices = []
    for i in range(4):
        selection = suite.select(
            ids, fixed, required, slice_day=day + timedelta(i), slice_size=3
        )
        assert selection[:4] == ["1", "4", "2", "3"]
        assert len(set(selection)) == 7
        slices.append(set(selection[4:]))
    assert set.union(*slices) == ids.keys() - set(fixed) - set(required)
    assert sum(map(len, slices)) == len(set.union(*slices))
    assert (
        suite.select(ids, fixed, required, slice_day=day, slice_size=3)[4:]
        == suite.select(
            dict(reversed(list(ids.items()))),
            fixed,
            required,
            slice_day=day,
            slice_size=3,
        )[4:]
    )
    # Verify opt-in selection as pure data; do not run a full corpus.
    assert set(suite.select(ids, fixed, required, full=True)) == ids.keys()


@pytest.fixture
def fake_suite(tmp_path, monkeypatch):
    directory = tmp_path / "example"
    directory.mkdir()
    for name, value in {
        "fixed": "passed\nregression\nnew\nknown-failure\nunavailable\nnot-in-manifest\n",
        "required": "# Permanent coverage cases\n",
        "passing": "# Do not remove entries\npassed\nregression\nunavailable\nnot-in-manifest\n",
    }.items():
        (directory / f"{name}.txt").write_text(value, encoding="utf-8")
    slots = []

    def allot(n, label):
        slots.append(n)
        return nullcontext()

    class Example:
        slice_size = 2
        failures_issue = "test-issue"

        def entries(self, *, offline):
            return {
                key: {"id": key}
                for key in (
                    "passed",
                    "new",
                    "regression",
                    "known-failure",
                    "unavailable",
                    "outside-fixed",
                )
            }

        def fetch(self, entry, *, offline):
            if entry["id"] == "unavailable":
                raise pinned.Unavailable("offline cache miss")
            assert entry["id"] != "outside-fixed"
            return Path(entry["id"])

        def prepare(self):
            pass

        def check(self, key, path):
            if key == "outside-fixed":
                pytest.fail("a non-sample entry was run")
            if key in ("regression", "known-failure"):
                raise ValueError("untranslated")

    monkeypatch.setattr(suite, "LISTS", tmp_path)
    monkeypatch.setattr(suite, "CORPORA", {"example": Example})
    monkeypatch.setattr(suite.slots, "allot", allot)
    return directory, slots


def test_command_regression_and_append_only_recording(fake_suite, monkeypatch, capsys):
    directory, slots = fake_suite
    passing = directory / "passing.txt"
    required = directory / "required.txt"
    old_passes, old_required = passing.read_bytes(), required.read_bytes()
    monkeypatch.setattr(sys, "argv", ["corpora"])
    assert suite.main() == 1
    output = capsys.readouterr()
    assert (
        "passed=1 newly-passing=1 regressed=1 known-failures=1 skipped=2" in output.out
    )
    assert "known failure: known-failure: untranslated (test-issue)" in output.err
    assert "skipped: unavailable: offline cache miss" in output.err
    assert passing.read_bytes() == old_passes
    assert required.read_bytes() == old_required
    monkeypatch.setattr(sys, "argv", ["corpora", "example", "--record"])
    assert suite.main() == 1
    assert passing.read_bytes() == old_passes + b"new\n"
    assert required.read_bytes() == old_required + b"regression\n"
    assert suite.main() == 1
    assert passing.read_bytes() == old_passes + b"new\n"
    assert required.read_bytes() == old_required + b"regression\n"
    assert slots and set(slots) == {1}


def test_default_can_pass_with_known_failures_and_skips(
    fake_suite, monkeypatch, capsys
):
    directory, _ = fake_suite
    # Reconstruct the pre-regression state (case not yet known to pass).
    (directory / "passing.txt").write_text("passed\nunavailable\n", encoding="utf-8")
    monkeypatch.setattr(sys, "argv", ["corpora", "--offline", "example"])
    assert suite.main() == 0
    assert (
        "passed=1 newly-passing=1 regressed=0 known-failures=2 skipped=2"
        in capsys.readouterr().out
    )


def test_unavailable_manifest_skips_without_preparing(fake_suite, monkeypatch, capsys):
    adapter = suite.CORPORA["example"]

    def unavailable(self, *, offline):
        assert offline
        raise pinned.Unavailable("offline: manifest not cached")

    monkeypatch.setattr(adapter, "entries", unavailable)
    monkeypatch.setattr(
        adapter, "prepare", lambda self: pytest.fail("unexpected build")
    )
    monkeypatch.setattr(sys, "argv", ["corpora", "--offline"])
    assert suite.main() == 0
    output = capsys.readouterr()
    assert (
        "passed=0 newly-passing=0 regressed=0 known-failures=0 skipped=1" in output.out
    )
    assert "offline: manifest not cached" in output.err


def test_corrupt_source_fails_instead_of_skipping(fake_suite, monkeypatch, capsys):
    def corrupt(self, entry, *, offline):
        raise ValueError("SHA-256 mismatch")

    monkeypatch.setattr(suite.CORPORA["example"], "fetch", corrupt)
    monkeypatch.setattr(sys, "argv", ["corpora"])
    assert suite.main() == 1
    assert "SHA-256 mismatch" in capsys.readouterr().err


def test_full_and_slice_are_mutually_exclusive(fake_suite, monkeypatch):
    monkeypatch.setattr(sys, "argv", ["corpora", "--full", "--slice"])
    with pytest.raises(SystemExit) as exc:
        suite.main()
    assert exc.value.code == 2
