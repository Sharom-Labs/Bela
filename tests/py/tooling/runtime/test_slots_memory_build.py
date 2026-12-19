"""The memory backstop and the machine-wide build lock (just/slots.py), with
mocked memory readings and a private lock directory per test."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import io
import json
import os
import selectors
import subprocess
import threading
import time
from contextlib import ExitStack
from types import SimpleNamespace

import pytest

from just import slots
from just.runtime import _slots_build, _slots_memory

ROOT = Path(__file__).resolve().parents[4]
GIB = _slots_memory.GIB

VM_STAT = """Mach Virtual Memory Statistics: (page size of 16384 bytes)
Pages free:                                     3083.
Pages active:                                 394005.
Pages inactive:                               386780.
Pages speculative:                              5929.
Pages throttled:                                   0.
Pages wired down:                             179361.
"""

MEMINFO = """MemTotal:       16384000 kB
MemFree:          512000 kB
MemAvailable:    4096000 kB
"""


@pytest.fixture
def directory(tmp_path, monkeypatch):
    for key in list(os.environ):
        if (
            key.startswith(("BELA_SLOTS", "BELA_BUILD_LOCK"))
            or key == _slots_build.PRIORITY
        ):
            monkeypatch.delenv(key)
    monkeypatch.setattr(slots, "DIR", tmp_path / "slots")
    monkeypatch.setattr(slots, "TOTAL", 4)
    monkeypatch.setattr(slots, "MAX_GRANT", 4)
    monkeypatch.setattr(slots, "_memory_low", lambda: False)
    monkeypatch.setattr(_slots_build, "DIR", tmp_path / "build")
    monkeypatch.setattr(_slots_build, "POLL", 0.02)
    # Do not permanently renice this pytest worker for synthetic gate markers.
    monkeypatch.setenv("BELA_SLOTS_GATE_NICE", "0")
    # The exclusive path; the second permit has its own tests below.
    monkeypatch.setenv("BELA_BUILD_SECOND_MIN_MEM", "0")
    return tmp_path


@pytest.mark.parametrize("priority", [False, True])
def test_background_work_yields_only_to_explicit_priority(
    directory, monkeypatch, priority
):
    # Ordinary cargo builds get a larger slot share, but should not force a
    # background job to discard its work. An explicit gate should.
    value = "1" if priority else "0"
    monkeypatch.setenv("BELA_BUILD_PRIORITY", value)
    monkeypatch.setenv("BELA_SLOTS_PRIORITY", value)
    assert not slots.priority_pending()
    with slots.build_lock("build"):
        assert slots.priority_pending() is priority
        with slots.allot(1, "build"):
            assert slots.priority_pending() is priority
    with slots.allot(1, "test"):
        assert slots.priority_pending() is priority
    assert not slots.priority_pending()


# -- memory readings and threshold ------------------------------------------


def test_vm_stat_counts_free_inactive_and_speculative_pages():
    assert _slots_memory.parse_vm_stat(VM_STAT) == (3083 + 386780 + 5929) * 16384
    assert _slots_memory.parse_vm_stat("garbage") is None


def test_meminfo_fields_are_bytes():
    info = _slots_memory.parse_meminfo(MEMINFO)
    assert info["MemAvailable"] == 4096000 * 1024
    assert info["MemTotal"] == 16384000 * 1024


@pytest.mark.parametrize(
    "value,expected",
    [
        (None, 3 * GIB),  # 3 GiB beats an eighth of 24 GiB
        ("", 3 * GIB),
        ("0", 0),
        ("25%", 6 * GIB),
        ("10%", int(2.4 * GIB)),
        ("4G", 4 * GIB),
        ("4GiB", 4 * GIB),
        ("512M", 512 * 1024**2),
        ("3", 3 * GIB),
        ("lots", 3 * GIB),
    ],
)
def test_threshold_setting(value, expected):
    assert _slots_memory.parse_threshold(value, 24 * GIB) == expected


def test_default_threshold_is_at_least_three_gib():
    assert _slots_memory.parse_threshold(None, 8 * GIB) == 3 * GIB
    assert _slots_memory.parse_threshold(None, None) == 3 * GIB
    assert _slots_memory.parse_threshold(None, 64 * GIB) == 8 * GIB


def test_low_compares_available_memory_with_the_threshold(monkeypatch):
    monkeypatch.setattr(_slots_memory, "available", lambda: 3 * GIB)
    assert _slots_memory.low(4 * GIB)
    assert not _slots_memory.low(2 * GIB)
    assert not _slots_memory.low(0)  # disabled
    monkeypatch.setattr(_slots_memory, "available", lambda: None)  # Windows
    assert not _slots_memory.low(4 * GIB)


def test_available_reads_this_platform_or_nothing():
    free = _slots_memory.available()
    if sys.platform == "darwin" or sys.platform.startswith("linux"):
        assert free is not None and free > 0
    else:
        assert free is None


# -- memory backstop ---------------------------------------------------------


def test_bare_units_skip_the_memory_backstop(directory, monkeypatch):
    def forbidden():
        raise AssertionError("a per-test unit must not wait for memory")

    monkeypatch.setattr(slots, "_memory_low", forbidden)
    held = slots.acquire(1, label="unit", patience=0, backstop=False)
    assert len(held) == 1
    held.release()


def test_elastic_allotment_does_not_grow_while_memory_is_low(directory, monkeypatch):
    monkeypatch.setattr(slots, "_memory_low", lambda: False)
    held = slots.acquire(1)
    elastic = slots._Elastic(held, 3, directory, "x", slots.DIR, slots.TOTAL)
    monkeypatch.setattr(slots, "_memory_low", lambda: True)
    elastic._grow()
    assert len(held) == 1
    monkeypatch.setattr(slots, "_memory_low", lambda: False)
    elastic._grow()
    assert len(held) == 3
    held.release()


# -- build lock --------------------------------------------------------------


def test_build_lock_is_exclusive_and_marks_the_environment(directory):
    with slots.build_lock("first") as held:
        assert len(held) == 1
        assert os.environ[_slots_build.HELD] == str(os.getpid())
        assert _slots_build.holder(_slots_build.DIR)["command"] == "first"
        # A build nested inside the holder does not wait for itself.
        with slots.build_lock("nested") as nested:
            assert len(nested) == 0
    assert _slots_build.HELD not in os.environ
    assert _slots_build.holder(_slots_build.DIR) is None


def test_build_lock_is_never_awaited_inside_a_slot_grant(directory, monkeypatch):
    monkeypatch.setenv("BELA_SLOTS", "2")
    with slots.build_lock("inside a grant") as held:
        assert len(held) == 0
    assert _slots_build.holder(_slots_build.DIR) is None


def test_build_lock_waits_for_memory_when_first_in_line(directory, monkeypatch):
    calls = []
    monkeypatch.setattr(slots, "_await_memory", lambda label: calls.append(label))
    with slots.build_lock("build"):
        assert calls == ["build"]


def lock_holder(directory):
    """A separate process holding the build lock until killed."""
    env = {k: v for k, v in os.environ.items() if not k.startswith("BELA_")}
    env.update(
        BELA_BUILD_LOCK_DIR=str(directory / "build"),
        BELA_SLOTS_MIN_FREE_MEM="0",
    )
    code = (
        f"import sys; sys.path.insert(0, {str(ROOT / 'just')!r}); import slots, time\n"
        "with slots.build_lock('holder'):\n"
        "    print('READY', flush=True)\n"
        "    time.sleep(60)\n"
    )
    child = subprocess.Popen(
        [sys.executable, "-c", code], env=env, stdout=subprocess.PIPE, text=True
    )
    assert child.stdout.readline().startswith("READY")
    return child


@pytest.mark.parametrize(
    ("second_permit", "free", "pressured"),
    [
        (None, None, False),  # the exclusive lock
        ("8G", 6 * GIB, False),  # a second permit, but memory is short
        ("8G", 12 * GIB, True),  # plenty "available", but macOS swaps
    ],
)
def test_build_waits_for_another_process_and_starts_when_it_exits(
    directory,
    monkeypatch,
    second_permit,
    free,
    pressured,
):
    if second_permit:
        monkeypatch.setenv("BELA_BUILD_SECOND_MIN_MEM", second_permit)
        monkeypatch.setattr(_slots_memory, "available", lambda: free)
        monkeypatch.setattr(_slots_memory, "pressured", lambda: pressured)
    monkeypatch.setattr(slots, "_memory_low", lambda: False)
    child = lock_holder(directory)
    waiting = threading.Event()

    class WaitNotice(io.StringIO):
        def write(self, text):
            if "waiting for the build lock" in text:
                waiting.set()
            return super().write(text)

    monkeypatch.setattr(sys, "stderr", WaitNotice())
    monkeypatch.setattr(_slots_build, "POLL", 0.01)
    got = []
    thread = threading.Thread(
        target=lambda: got.append(_slots_build.acquire("second", ready=None))
    )
    thread.start()
    try:
        assert waiting.wait(5), "second process did not report waiting for the lock"
        assert not got  # the holder is alive
        assert _slots_build.holder(_slots_build.DIR)["command"] == "holder"
    finally:
        child.kill()  # the kernel drops its lock
        child.wait()
        thread.join(5)
    assert not thread.is_alive()
    assert len(got[0]) == 1  # the primary lock, once the holder exits
    assert [h["command"] for h in _slots_build.holders(_slots_build.DIR)] == ["second"]
    got[0].release()


def test_waiters_are_served_in_arrival_order(directory):
    build = _slots_build.DIR
    build.mkdir(parents=True)
    earlier = _slots_lock_take(build, "queue0.lock")
    (build / "queue0.info").write_text('{"arrival": 1.0}')
    assert not _slots_build._first(build, "queue1.lock", 2.0)
    assert _slots_build._first(build, "queue1.lock", 0.5)
    # A waiter that has not written its arrival yet came later.
    (build / "queue0.info").unlink()
    assert _slots_build._first(build, "queue1.lock", 2.0)
    earlier.release()
    # A released queue file no longer counts, whatever its info says.
    (build / "queue0.info").write_text('{"arrival": 1.0}')
    assert _slots_build._first(build, "queue1.lock", 2.0)


def _slots_lock_take(directory, name):
    return slots.Held(slots._take(directory, [name], 1))


# -- command line, recipes and status ----------------------------------------


def test_command_line_build_flag(directory, monkeypatch):
    calls = []
    monkeypatch.setattr(
        slots,
        "run",
        lambda command, **kw: (
            calls.append((command, kw)) or subprocess.CompletedProcess(command, 0)
        ),
    )
    assert slots.main(["--build", "-n", "2", "--", "cargo", "build"]) == 0
    assert slots.main(["-n", "1", "--build", "--", "uv", "sync"]) == 0
    assert slots.main(["--", "pytest"]) == 0
    assert [(c, kw["want"], kw["build"]) for c, kw in calls] == [
        (["cargo", "build"], 2, True),
        (["uv", "sync"], 1, True),
        (["pytest"], slots.TOTAL, False),
    ]


@pytest.mark.skipif(os.name != "posix", reason="POSIX process niceness")
@pytest.mark.parametrize("priority", [False, True])
def test_build_child_keeps_launch_priority_without_an_overlapping_gate(
    directory, monkeypatch, priority
):
    monkeypatch.setenv("BELA_BUILD_PRIORITY", "1" if priority else "0")
    parent = os.getpriority(os.PRIO_PROCESS, 0)
    child = slots.run(
        [sys.executable, "-c", "import os; print(os.getpriority(os.PRIO_PROCESS, 0))"],
        build=True,
        check=True,
        capture_output=True,
        text=True,
    )
    assert int(child.stdout) == parent


def test_build_flag_refuses_scripts(directory, monkeypatch):
    monkeypatch.setattr(slots, "run", lambda command, **kw: pytest.fail("ran"))
    for command in (
        ["python", "target/evidence.py"],
        ["uv", "run", "--no-sync", "target/po4-evidence/resume.py"],
        [".venv/bin/python", "target/build.py"],
        ["uv", "run", "pytest"],
    ):
        with pytest.raises(SystemExit, match="one compile step"):
            slots.main(["--build", "--", *command])
    assert slots.compile_command(["cargo", "test", "--no-run"])
    assert slots.compile_command(["/usr/bin/cargo", "build"])
    assert slots.compile_command(["uv", "--no-progress", "build", "--wheel"])
    assert slots.compile_command(["maturin", "develop"])
    assert slots.compile_command(["rustup", "run", "nightly", "cargo", "udeps"])
    assert not slots.compile_command(["rustup", "run", "nightly", "python", "x.py"])


def test_status_shows_memory_and_the_build_lock(directory, monkeypatch, capsys):
    monkeypatch.setattr(_slots_memory, "available", lambda: 7 * GIB)
    monkeypatch.setattr(_slots_memory, "total", lambda: 24 * GIB)
    monkeypatch.delenv("BELA_SLOTS_MIN_FREE_MEM", raising=False)
    with slots.build_lock("cargo build --workspace"):
        slots.status()
    out = capsys.readouterr().out
    assert "memory: 7.0 GiB available of 24.0 GiB (backstop 3.0 GiB)" in out
    assert "build lock: pid" in out and "cargo build --workspace" in out
    slots.status()
    assert "build lock: free; 0 waiting" in capsys.readouterr().out


# -- the memory-gated second build -------------------------------------------


def second_build(directory, monkeypatch, free, pressured=False):
    monkeypatch.setenv("BELA_BUILD_SECOND_MIN_MEM", "8G")
    monkeypatch.setattr(_slots_memory, "available", lambda: free)
    monkeypatch.setattr(_slots_memory, "pressured", lambda: pressured)
    monkeypatch.setattr(slots, "_memory_low", lambda: False)
    child = lock_holder(directory)
    got = []
    thread = threading.Thread(
        target=lambda: got.append(_slots_build.acquire("second", ready=None))
    )
    thread.start()
    return child, thread, got


def test_second_build_starts_while_memory_is_plentiful(directory, monkeypatch):
    child, thread, got = second_build(directory, monkeypatch, 12 * GIB)
    try:
        thread.join(5)
        assert len(got[0]) == 1
        names = [h["command"] for h in _slots_build.holders(_slots_build.DIR)]
        assert names == ["holder", "second"]
        got[0].release()
    finally:
        child.kill()
        child.wait()


def test_second_threshold_setting(monkeypatch):
    monkeypatch.delenv("BELA_BUILD_SECOND_MIN_MEM", raising=False)
    assert _slots_build.second_threshold() == 8 * GIB
    monkeypatch.setenv("BELA_BUILD_SECOND_MIN_MEM", "0")
    assert _slots_build.second_threshold() == 0
    assert not _slots_build.second_allowed()
    monkeypatch.setenv("BELA_BUILD_SECOND_MIN_MEM", "10G")
    assert _slots_build.second_threshold() == 10 * GIB


@pytest.mark.parametrize(
    ("value", "expected"), [(None, 2), ("", 2), ("4", 4), ("0", 0), ("warn", 2)]
)
def test_pressure_limit_setting(value, expected):
    assert _slots_memory.parse_pressure_limit(value) == expected


def test_pressure_at_or_above_the_limit_counts_as_low_memory():
    assert _slots_memory.pressured(level=2, limit=2)
    assert _slots_memory.pressured(level=4, limit=2)
    assert not _slots_memory.pressured(level=1, limit=2)
    assert not _slots_memory.pressured(level=4, limit=0)  # disabled
    assert not _slots_memory.pressured(level=None, limit=2)  # not macOS


def test_memory_backstop_includes_pressure(monkeypatch):
    monkeypatch.setattr(_slots_memory, "low", lambda minimum=None: False)
    monkeypatch.setattr(_slots_memory, "pressured", lambda: True)
    assert slots._memory_low()
    monkeypatch.setattr(_slots_memory, "pressured", lambda: False)
    assert not slots._memory_low()


def test_build_lock_holder_gets_a_priority_share(directory, monkeypatch):
    # Cargo fixes its job count at start: a build granted the ordinary fair
    # share (6 slots / 4 commands = 2) would compile on two cores to the end.
    monkeypatch.setattr(slots, "TOTAL", 6)
    others = [slots.acquire(1) for _ in range(3)]
    ordinary = slots.acquire(6, patience=0)
    assert len(ordinary) == 2
    ordinary.release()
    with slots.build_lock("cargo build"):
        build = slots.acquire(6, patience=0)
        assert len(build) == 3  # max(ceil(6 / 2), 6 - 3 others)
        build.release()
    monkeypatch.setenv("BELA_SLOTS_BUILD_PRIORITY", "0")
    with slots.build_lock("cargo build"):
        build = slots.acquire(6, patience=0)
        assert len(build) == 2
        build.release()
    after = slots.acquire(6, patience=0)  # outside the lock: ordinary again
    assert len(after) == 2
    after.release()
    for held_slot in others:
        held_slot.release()


def test_cancel_removes_build_queue_registration(directory):
    class CIStarted(Exception):
        pass

    def cancel():
        assert _slots_build.locked(directory, _slots_build.queue_names())
        raise CIStarted

    with pytest.raises(CIStarted):
        _slots_build.acquire("background", directory=directory, check=cancel)
    assert not _slots_build.locked(directory, _slots_build.queue_names())
    assert not _slots_build.holders(directory)


def test_lane_tests_and_builds_can_start_between_gate_stages(directory, monkeypatch):
    with ExitStack() as stack:
        with monkeypatch.context() as gate:
            gate.setenv("BELA_BUILD_PRIORITY", "1")
            stack.enter_context(_slots_build.gate_session())
        with slots.allot(1, "lane test") as grant:
            assert grant == 1 and slots.priority_pending()
        with slots.build_allot(1, "lane build") as (grant, permit):
            assert grant == 1 and len(permit) == 1 and slots.priority_pending()


@pytest.mark.parametrize(
    "occupied_slots", [0, 1, 2], ids=["ticket", "partial", "no-cpus"]
)
def test_gate_build_overtakes_lane_waiting_for_cpus(
    directory, monkeypatch, occupied_slots
):
    """Even a partial CPU grant cannot pin a build permit or block the gate."""
    monkeypatch.setattr(slots, "GATE_RESERVE", 2)
    monkeypatch.setattr(slots, "BUILD_PRIORITY_PATIENCE", float("inf"))
    slots.DIR.mkdir()
    lane_slots = ["slot2.lock", "slot3.lock"]
    with ExitStack() as stack:
        if occupied_slots:
            occupied = slots.Held(slots._take(slots.DIR, lane_slots, occupied_slots))
        else:
            occupied = _slots_lock_take(slots.DIR, "ticket.lock")
        stack.callback(occupied.release)
        events = []

        def poll(_):
            assert not _slots_build.holders(_slots_build.DIR)
            if not events:
                assert (
                    slots._locked(slots.DIR, lane_slots) == lane_slots[:occupied_slots]
                )
                if not occupied_slots:
                    assert slots._locked(slots.DIR, ["ticket.lock"]) == ["ticket.lock"]
                with monkeypatch.context() as gate:
                    gate.setenv("BELA_BUILD_PRIORITY", "1")
                    gate.setenv("BELA_SLOTS_PRIORITY", "1")
                    stack.enter_context(_slots_build.gate_session())
                    with slots.build_allot(1, "gate build") as (jobs, _):
                        assert jobs == 1
                        assert slots.priority_pending()
                        events.append("gate build")
                occupied.release()
            else:
                pytest.fail("lane waited for gate release after CPUs became available")

        monkeypatch.setattr(
            _slots_build,
            "time",
            SimpleNamespace(monotonic=time.monotonic, time=time.time, sleep=poll),
        )
        with slots.build_allot(2, "lane build") as (jobs, permit):
            assert jobs == 2
            assert len(permit) == 1
            events.append("lane build")
        assert events == ["gate build", "lane build"]
        assert slots.priority_pending()
    assert not _slots_build.holders(_slots_build.DIR)
    assert not slots._locked(slots.DIR, slots._slot_names(slots.TOTAL))


@pytest.mark.parametrize("second_permit", [False, True])
def test_gate_build_starts_while_lane_build_is_running(
    directory, monkeypatch, second_permit
):
    """A gate can start on its reserved CPUs without stopping lane builds."""
    monkeypatch.setattr(slots, "GATE_RESERVE", 2)
    env = {k: v for k, v in os.environ.items() if not k.startswith("BELA_")}
    env.update(
        BELA_BUILD_LOCK_DIR=str(directory / "build"),
        BELA_SLOTS_DIR=str(directory / "slots"),
        BELA_SLOTS_TOTAL="4",
        BELA_SLOTS_GATE_RESERVE="2",
        BELA_SLOTS_MIN_FREE_MEM="0",
        BELA_SLOTS_MEM_PRESSURE="0",
        BELA_WAIT_LOG="",
    )
    code = (
        "import sys; from just import slots\n"
        "with slots.build_allot(1, 'admitted lane'):\n"
        "    print('READY', flush=True)\n"
        "    assert sys.stdin.readline().strip() == 'finish'\n"
        "    print('FINISHED', flush=True)\n"
    )
    child = subprocess.Popen(
        [sys.executable, "-c", code],
        cwd=ROOT,
        env=env,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
    )
    with ExitStack() as stack:

        def clean_up():
            if child.poll() is None:
                child.kill()
            child.wait(timeout=5)

        stack.callback(clean_up)
        assert child.stdout.readline().strip() == "READY"
        if second_permit:
            second = _slots_lock_take(_slots_build.DIR, _slots_build.SECOND)
            assert len(second) == 1
            stack.callback(second.release)
        monkeypatch.setenv("BELA_BUILD_PRIORITY", "1")
        monkeypatch.setenv("BELA_SLOTS_PRIORITY", "1")
        deadline = time.monotonic() + 2

        def check():
            if time.monotonic() > deadline:
                pytest.fail("gate waited for the running lane build")

        with slots.build_allot(2, "gate build", check=check) as (jobs, _):
            assert jobs == 2 and child.poll() is None
            assert _slots_build.holder(_slots_build.DIR)["command"] == "admitted lane"
            assert slots.priority_pending()
        assert not slots.priority_pending()
        out, _ = child.communicate("finish\n", timeout=5)
        assert child.returncode == 0 and out.strip() == "FINISHED"


@pytest.mark.skipif(not hasattr(os, "setpriority"), reason="POSIX process priority")
@pytest.mark.parametrize("gate_first", [False, True])
def test_gate_lowers_lane_build_and_its_children_without_waiting(
    directory, monkeypatch, gate_first
):
    monkeypatch.delenv("BELA_SLOTS_GATE_NICE")
    monkeypatch.setattr(slots, "GATE_RESERVE", 2)
    env = os.environ.copy()
    env.update(
        BELA_BUILD_LOCK_DIR=str(_slots_build.DIR),
        BELA_SLOTS_DIR=str(slots.DIR),
        BELA_SLOTS_TOTAL="4",
        BELA_SLOTS_GATE_RESERVE="2",
        BELA_SLOTS_MIN_FREE_MEM="0",
        BELA_SLOTS_MEM_PRESSURE="0",
    )
    code = """
import json, os, subprocess, sys
from just import slots

with slots.build_allot(1, 'lane build'):
    with subprocess.Popen(
        [sys.executable, '-c', 'import sys; sys.stdin.read()'],
        stdin=subprocess.PIPE,
    ) as compiler:
        print(json.dumps([compiler.pid, os.getpriority(os.PRIO_PROCESS, 0)]), flush=True)
        try:
            sys.stdin.readline()
        finally:
            compiler.communicate(timeout=5)
"""
    original = os.getpriority(os.PRIO_PROCESS, 0)
    with ExitStack() as stack:

        def begin_gate():
            with monkeypatch.context() as gate:
                gate.setenv("BELA_BUILD_PRIORITY", "1")
                stack.enter_context(_slots_build.gate_session())

        if gate_first:
            begin_gate()
        with subprocess.Popen(
            [sys.executable, "-c", code],
            cwd=ROOT,
            env=env,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            start_new_session=True,
        ) as lane:
            try:
                with selectors.DefaultSelector() as ready:
                    ready.register(lane.stdout, selectors.EVENT_READ)
                    assert ready.select(timeout=5), "gate blocked lane build admission"
                compiler, initial = json.loads(lane.stdout.readline())
                assert initial == (max(original, 10) if gate_first else original)
                if not gate_first:
                    begin_gate()
                assert slots.priority_pending()
                assert os.getpriority(os.PRIO_PROCESS, lane.pid) == max(original, 10)
                assert os.getpriority(os.PRIO_PROCESS, compiler) == max(original, 10)
                assert os.getpriority(os.PRIO_PROCESS, 0) == original
            finally:
                try:
                    lane.communicate("finish\n", timeout=8)
                except subprocess.TimeoutExpired:
                    from just.runtime.portable import kill_tree

                    kill_tree(lane)
                    lane.wait(timeout=5)
                    raise
            assert lane.returncode == 0


def test_gate_tooling_subprocess_can_enter_the_active_gate(directory, monkeypatch):
    monkeypatch.setenv("BELA_BUILD_PRIORITY", "1")
    monkeypatch.setenv("BELA_BUILD_LOCK_DIR", str(directory / "build"))
    with _slots_build.gate_session():
        subprocess.run(
            [
                sys.executable,
                "-c",
                (
                    "from just.runtime._slots_build import gate_session\n"
                    "with gate_session():\n"
                    "    pass\n"
                ),
            ],
            cwd=ROOT,
            check=True,
            timeout=5,
        )
        assert slots.priority_pending()
    assert not slots.priority_pending()


def test_build_already_admitted_can_finish_when_gate_starts(directory, monkeypatch):
    """A lane must not wait for the gate while holding the permit it needs."""
    monkeypatch.delenv("BELA_BUILD_PRIORITY", raising=False)
    with slots.build_lock("admitted lane Cargo"):
        monkeypatch.setenv("BELA_BUILD_PRIORITY", "1")
        with _slots_build.gate_session():
            monkeypatch.delenv("BELA_BUILD_PRIORITY")

            def blocked(*args):
                pytest.fail("admitted build yielded its CPU grant to the gate")

            monkeypatch.setattr(
                _slots_build,
                "time",
                SimpleNamespace(monotonic=time.monotonic, sleep=blocked),
            )
            with slots.allot(1, "admitted lane Cargo") as grant:
                assert grant == 1


def test_lane_waiting_for_capacity_can_finish_admission_during_gate(
    directory, monkeypatch
):
    slots.DIR.mkdir()
    with ExitStack() as stack:
        occupied = _slots_lock_take(slots.DIR, "slot1.lock")
        stack.callback(occupied.release)

        def announce():
            if not slots.priority_pending() and slots._locked(
                slots.DIR, ["slot0.lock"]
            ):
                with monkeypatch.context() as gate:
                    gate.setenv("BELA_BUILD_PRIORITY", "1")
                    stack.enter_context(_slots_build.gate_session())
                occupied.release()

        held = slots.acquire(2, total=2, backstop=False, check=announce)
        try:
            assert len(held) == 2 and slots.priority_pending()
        finally:
            held.release()


def test_gate_build_wait_names_the_other_priority_build_every_30_seconds(
    directory, monkeypatch, capsys
):
    monkeypatch.setenv("BELA_BUILD_PRIORITY", "1")
    clock = [0]
    with slots.build_lock("other priority wheel") as first:
        # Model a competing standalone process, not a nested acquisition.
        monkeypatch.delenv(_slots_build.HELD)

        def sleep(_):
            clock[0] += 10
            if clock[0] == 70:
                first.release()

        monkeypatch.setattr(
            _slots_build,
            "time",
            SimpleNamespace(monotonic=lambda: clock[0], time=time.time, sleep=sleep),
        )
        with slots.build_lock("gate extension"):
            pass
    log = capsys.readouterr().err.splitlines()
    assert len(log) == 3
    for line, seconds in zip(log, (0, 30, 60), strict=True):
        assert (
            f"waiting for the gate build permit (held by pid {os.getpid()}: other priority wheel)"
            in line
        )
        assert f"({seconds}s so far)" in line
