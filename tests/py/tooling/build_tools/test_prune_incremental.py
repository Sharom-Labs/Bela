"""Pruning must not race Cargo or follow profiles outside the target."""

import json
import os

import pytest

from just.build_tools import prune_incremental as prune
from just.runtime._slots_lock import take, unlock


def two_sessions(profile):
    crate = profile / "incremental" / "crate"
    previous = crate / "s-1-a-older"
    previous.mkdir(parents=True)
    (previous / "cache").write_bytes(b"old")
    (crate / "s-2-b-newer").mkdir()
    (crate / "s-1-a-older.lock").touch()
    os.utime(previous, (1, 1))
    return previous


@pytest.mark.parametrize("same_checkout", [True, False])
def test_lane_build_permits_protect_only_their_worktree(
    tmp_path, monkeypatch, same_checkout
):
    locks = tmp_path / "locks"
    locks.mkdir()
    monkeypatch.setattr(prune._slots_build, "DIR", locks)
    target = tmp_path / "checkout" / "target"
    previous = two_sessions(target / "debug")
    cwd = target.parent if same_checkout else tmp_path / "other"
    (locks / "build2.info").write_text(json.dumps({"cwd": str(cwd)}))
    [lock] = take(locks, [prune._slots_build.SECOND], 1)
    try:
        prune.prune(target, None, False)
        assert previous.exists() == same_checkout
    finally:
        unlock(lock)
    prune.prune(target, None, False)
    assert not previous.exists()


def test_locked_profile_is_skipped_without_blocking_other_profiles(
    tmp_path, monkeypatch
):
    monkeypatch.setattr(prune._slots_build, "DIR", tmp_path / "unused-locks")
    debug = tmp_path / "debug"
    previous = two_sessions(debug)
    cross = two_sessions(tmp_path / "triple" / "release")
    [lock] = take(debug, [".cargo-lock"], 1)
    try:
        prune.prune(tmp_path, None, False)
        assert previous.exists() and not cross.exists()
    finally:
        unlock(lock)


def test_dry_run_does_not_create_a_profile_lock(tmp_path, monkeypatch):
    monkeypatch.setattr(prune._slots_build, "DIR", tmp_path / "unused-locks")
    profile = tmp_path / "debug"
    previous = two_sessions(profile)
    assert prune.prune(tmp_path, None, True) == 3
    assert previous.exists() and not (profile / ".cargo-lock").exists()
