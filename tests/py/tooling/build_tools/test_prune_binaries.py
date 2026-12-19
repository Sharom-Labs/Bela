"""Superseded test binaries are pruned without touching anything still needed."""

import importlib.util
import os
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
spec = importlib.util.spec_from_file_location(
    "prune_incremental", ROOT / "just" / "build_tools" / "prune_incremental.py"
)
prune_incremental = importlib.util.module_from_spec(spec)
spec.loader.exec_module(prune_incremental)

HOUR = 3600.0


def make(path: Path, age_hours: float, executable: bool = True) -> Path:
    path.write_bytes(b"x" * 10)
    if executable:
        path.chmod(0o755)
    stamp = time.time() - age_hours * HOUR
    os.utime(path, (stamp, stamp))
    return path


def test_only_old_superseded_executables_are_deleted(tmp_path):
    deps = tmp_path / "debug" / "deps"
    deps.mkdir(parents=True)
    newest = make(deps / "suite-aaaaaaaaaaaaaaaa", 30)
    old = make(deps / "suite-bbbbbbbbbbbbbbbb", 40)
    old_d = make(deps / "suite-bbbbbbbbbbbbbbbb.d", 40, executable=False)
    recent = make(deps / "suite-cccccccccccccccc", 31)  # superseded, but young
    lone = make(deps / "other-dddddddddddddddd", 100)  # the only copy
    rlib = make(deps / "libcore-eeeeeeeeeeeeeeee.rlib", 100, executable=False)
    unhashed = make(deps / "suite", 100)

    freed = prune_incremental.prune_binaries(
        tmp_path / "debug", time.time() - 29 * HOUR, min_age_hours=6, dry_run=False
    )

    assert freed == 10
    assert not old.exists() and not old_d.exists()
    for kept in (newest, recent, lone, rlib, unhashed):
        assert kept.exists()


def test_only_old_objects_without_an_executable_or_library_are_deleted(tmp_path):
    deps = tmp_path / "debug" / "deps"
    deps.mkdir(parents=True)
    make(deps / "suite-aaaaaaaaaaaaaaaa", 30)
    make(deps / "libcore-bbbbbbbbbbbbbbbb.rlib", 30, executable=False)
    kept = [
        make(deps / f"{owner}.x1.y2.rcgu.o", 40, executable=False)
        for owner in ("suite-aaaaaaaaaaaaaaaa", "core-bbbbbbbbbbbbbbbb")
    ]
    young = make(deps / "gone-cccccccccccccccc.x.rcgu.o", 1, executable=False)
    orphan = make(deps / "gone-dddddddddddddddd.x.rcgu.o", 40, executable=False)

    freed = prune_incremental.prune_orphan_objects(
        deps, time.time(), min_age_hours=6, dry_run=False
    )

    assert freed == 10 and not orphan.exists()
    assert young.exists() and all(path.exists() for path in kept)


def test_only_day_old_superseded_library_copies_are_deleted(tmp_path):
    deps = tmp_path / "debug" / "deps"
    deps.mkdir(parents=True)
    newest = make(deps / "libpolys-aaaaaaaaaaaaaaaa.rlib", 30, executable=False)
    make(deps / "libpolys-aaaaaaaaaaaaaaaa.rmeta", 30, executable=False)
    old = [
        make(deps / f"libpolys-bbbbbbbbbbbbbbbb.{ext}", 60, executable=False)
        for ext in ("rlib", "rmeta")
    ]
    same_day = make(deps / "libpolys-cccccccccccccccc.rlib", 40, executable=False)
    lone = make(deps / "libcore-dddddddddddddddd.rlib", 100, executable=False)

    freed = prune_incremental.prune_superseded_libraries(
        deps, time.time() - 29 * HOUR, min_age_hours=6, dry_run=False
    )

    assert freed == 20 and not any(path.exists() for path in old)
    assert newest.exists() and same_day.exists() and lone.exists()
