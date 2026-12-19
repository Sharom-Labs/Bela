"""Machine-wide CPU slots (just/slots.py) in a private directory per test."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import contextlib
import os
import subprocess
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from types import SimpleNamespace

import pytest
import slots

ROOT = Path(__file__).resolve().parents[4]


def held(directory, total):
    return len(slots._locked(directory, slots._slot_names(total)))


def holder(directory, total, want, *, nested=""):
    """A separate process holding want slots until killed; prints READY k."""
    env = {k: v for k, v in os.environ.items() if not k.startswith("BELA_SLOTS")}
    env.update(
        BELA_SLOTS_DIR=str(directory),
        BELA_SLOTS_TOTAL=str(total),
        BELA_SLOTS_MIN_FREE_MEM="0",
    )
    code = (
        f"import sys; sys.path.insert(0, {str(ROOT / 'just')!r}); import slots, time\n"
        f"with slots.allot({want}, 'holder') as k:\n"
        f"    {nested or 'pass'}\n"
        "    print('READY', k, flush=True)\n"
        "    time.sleep(60)\n"
    )
    child = subprocess.Popen(
        [sys.executable, "-c", code], env=env, stdout=subprocess.PIPE, text=True
    )
    lines = []
    while not (line := child.stdout.readline()).startswith("READY"):
        assert line, lines
        lines.append(line.strip())
    holder.output = lines
    return child, int(line.split()[1])


@pytest.fixture
def directory(tmp_path, monkeypatch):
    for key in list(os.environ):
        if key.startswith("BELA_SLOTS"):
            monkeypatch.delenv(key)
    monkeypatch.setattr(slots, "DIR", tmp_path)
    monkeypatch.setattr(slots, "TOTAL", 4)
    monkeypatch.setattr(slots, "_memory_low", lambda: False)  # nor its memory
    return tmp_path


def test_acquire_and_release(directory):
    first = slots.acquire(3)
    assert len(first) == 3 and held(directory, 4) == 3
    # Only one is free: after the (here zero) patience, take what there is.
    second = slots.acquire(4, patience=0)
    assert len(second) == 1 and held(directory, 4) == 4
    first.release()
    second.release()
    assert held(directory, 4) == 0


def test_fair_share_counts_commands_holding_or_waiting(directory):
    other = slots.acquire(1)  # a second registered command
    mine = slots.acquire(4)
    assert len(mine) == 2  # ceil(4 slots / 2 commands)
    mine.release()
    other.release()


def test_kill_releases_slots_immediately(directory):
    child, k = holder(directory, 4, 4)
    assert k == 4 and held(directory, 4) == 4
    child.kill()  # SIGKILL on POSIX: no cleanup code runs
    child.wait()
    started = time.monotonic()
    again = slots.acquire(4, patience=0)
    assert len(again) == 4 and time.monotonic() - started < 1
    again.release()


def test_children_inherit_the_allotment(directory):
    probe = (
        f"import sys; sys.path.insert(0, {str(ROOT / 'just')!r}); import slots; "
        "print(slots.allot(None).__enter__())"
    )
    nested = (
        f"out = __import__('subprocess').run([sys.executable, '-c', {probe!r}], "
        "capture_output=True, text=True, check=True).stdout; "
        "print('NESTED', out.strip(), flush=True)"
    )
    child, k = holder(directory, 4, 2, nested=nested)
    try:
        assert holder.output == ["NESTED 2"]
        assert k == 2 and held(directory, 4) == 2  # the child took none
    finally:
        child.kill()
        child.wait()


def test_waiting_command_starts_when_a_holder_exits(directory, capsys, monkeypatch):
    child, _ = holder(directory, 4, 4)

    def before_retry(_delay):
        assert child.poll() is None and held(directory, 4) == 4
        child.kill()
        child.wait(timeout=10)

    # Kill the real holder only after the waiting command tries and fails to
    # lock slots. Keep the real monotonic clock and slot file locks.
    monkeypatch.setattr(
        slots,
        "time",
        SimpleNamespace(monotonic=time.monotonic, sleep=before_retry, time=time.time),
    )
    try:
        got = slots.acquire(2, label="me")
        try:
            assert len(got) == 2 and child.poll() is not None
        finally:
            got.release()
        assert "me waiting for 2 more CPU slot(s)" in capsys.readouterr().err
    finally:
        if child.poll() is None:
            child.kill()
        child.wait(timeout=10)
        child.stdout.close()


@pytest.mark.parametrize("allotment", [2, None])
def test_units_keep_a_commands_workers_within_its_allotment(
    directory, allotment, monkeypatch
):
    # With an allotment the workers share its units; bare units each take a
    # machine-wide slot, so every slot is used and never more.
    grant = slots.allot(allotment) if allotment else contextlib.nullcontext()
    with grant as k:
        assert k == allotment
        busy, peak, lock = [0], [0], threading.Lock()
        full, contended, release = (threading.Event() for _ in range(3))
        capacity = allotment or 4
        take = slots._take

        def observed_take(path, names, count):
            result = take(path, names, count)
            if count and names[0].startswith("slot") and not result:
                contended.set()
            return result

        monkeypatch.setattr(slots, "_take", observed_take)

        def work():
            with slots.unit():
                with lock:
                    busy[0] += 1
                    peak[0] = max(peak[0], busy[0])
                    if busy[0] == capacity:
                        full.set()
                assert release.wait(10)
                with lock:
                    busy[0] -= 1

        with ThreadPoolExecutor(max_workers=10) as executor:
            workers = [executor.submit(work) for _ in range(10)]
            try:
                assert full.wait(10) and contended.wait(10)
            finally:
                release.set()
            for worker in workers:
                worker.result(timeout=10)
        assert peak[0] == capacity
    assert held(directory, 4) == 0 and "BELA_SLOTS" not in os.environ


def wait_for(condition, seconds=10):
    deadline = time.monotonic() + seconds
    while not condition():
        assert time.monotonic() < deadline
        time.sleep(0.01)


def test_elastic_allotment_grows_into_freed_slots(directory, monkeypatch):
    monkeypatch.setattr(slots, "GROW_SECONDS", 0.02)
    monkeypatch.setattr(slots, "PATIENCE", 0.1)
    child, _ = holder(directory, 4, 3)
    with slots.allot(4, elastic=True) as k:
        assert k == 1 and os.environ["BELA_SLOTS_MAX"] == "4"
        assert slots.ceiling(k) == 4
        local = Path(os.environ["BELA_SLOTS_LOCAL"])
        assert slots._capacity(local, 0) == 1
        child.kill()
        child.wait()
        wait_for(lambda: slots._capacity(local, 0) == 4)
        assert held(directory, 4) == 4
        # The command's workers can now hold four units at once.
        units = [slots.take_unit() for _ in range(4)]
        assert all(len(unit) == 1 for unit in units)
        for unit in units:
            unit.release()
    assert held(directory, 4) == 0 and "BELA_SLOTS_MAX" not in os.environ


def test_elastic_allotment_yields_to_a_waiting_command(directory, monkeypatch):
    monkeypatch.setattr(slots, "GROW_SECONDS", 0.001)
    with slots.allot(4, elastic=True) as k:
        assert k == 4
        local = Path(os.environ["BELA_SLOTS_LOCAL"])
        other = slots.acquire(2, patience=30)  # waits while all four are held
        assert len(other) == 2
        # Shrunk to the fair share of two commands, and stays there while
        # nothing is free.
        assert slots._capacity(local, 0) == 2 and held(directory, 4) == 4
        other.release()
        wait_for(lambda: slots._capacity(local, 0) == 4)
    assert held(directory, 4) == 0


def test_inelastic_allotment_keeps_its_size(directory, monkeypatch):
    monkeypatch.setattr(slots, "PATIENCE", 0.001)

    def unexpected_resizer(*args, **kwargs):
        pytest.fail("an inelastic allotment started an elastic resizer")

    monkeypatch.setattr(slots, "_Elastic", unexpected_resizer)
    child, _ = holder(directory, 4, 3)
    try:
        with slots.allot(4) as k:
            child.kill()
            child.wait(timeout=10)
            assert k == 1 and held(directory, 4) == 1
            assert slots.ceiling(k) == 1
    finally:
        if child.poll() is None:
            child.kill()
        child.wait(timeout=10)
        child.stdout.close()


@pytest.mark.parametrize("compiler", ["present", "missing", "no-sibling"])
def test_windows_linker_environment(tmp_path, monkeypatch, compiler):
    monkeypatch.setattr(slots.sys, "platform", "win32")
    git = tmp_path / "Git" / "usr" / "bin"
    tools = tmp_path / "Visual Studio" / "VC" / "bin"
    for directory in (git, tools):
        directory.mkdir(parents=True)
    (git / "link.exe").touch()
    cl = tools / "cl.exe"
    if compiler != "missing":
        cl.touch()
    linker = tools / "link.exe"
    if compiler == "present":
        linker.touch()
    path = os.pathsep.join([str(git), str(tools)])

    def which(name, *, path):
        assert name == "cl.exe"
        assert path.split(os.pathsep)[0] in {str(git), str(tools)}
        return str(cl) if cl.is_file() else None

    monkeypatch.setattr(slots.shutil, "which", which)
    key = "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER"
    env = slots.environment(1, {"PATH": path})
    assert env.get(key) == (str(linker) if compiler == "present" else None)
    assert env["PATH"].split(os.pathsep)[0] == str(
        tools if compiler == "present" else git
    )
    assert slots.environment(1, {"PATH": path, key: "custom.exe"})[key] == "custom.exe"


def test_msvc_discovery_leaves_posix_unchanged(monkeypatch):
    monkeypatch.setattr(slots.sys, "platform", "darwin")
    assert slots.environment(1, {"PATH": "/opt/bin"})["PATH"] == "/opt/bin"
    assert slots.msvc_linker({"PATH": "/opt/bin"}) is None
