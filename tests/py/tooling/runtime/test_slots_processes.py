"""Process-level CPU slots (just/slots.py): bare units, nested grants, the
memory backstop and status, in a private slot directory per test."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import os
import subprocess
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from types import SimpleNamespace

import pytest
import slots

ROOT = Path(__file__).resolve().parents[4]


def held(directory, total=4):
    return len(slots._locked(directory, slots._slot_names(total)))


@pytest.fixture
def directory(tmp_path, monkeypatch):
    for key in list(os.environ):
        if key.startswith("BELA_SLOTS"):
            monkeypatch.delenv(key)
    monkeypatch.setattr(slots, "DIR", tmp_path)
    monkeypatch.setattr(slots, "TOTAL", 4)
    monkeypatch.setattr(slots, "_memory_low", lambda: False)
    return tmp_path


@pytest.fixture
def polling_clock(monkeypatch):
    """Drive the slots polling loop without replacing locks or backstops."""
    clock = SimpleNamespace(now=0.0, on_sleep=lambda: None)

    def sleep(delay):
        clock.now += delay
        assert 0 < delay and clock.now < 10, "polling failed to make progress"
        clock.on_sleep()

    # Don't patch the shared stdlib time module (pytest uses it too).
    monkeypatch.setattr(
        slots,
        "time",
        SimpleNamespace(monotonic=lambda: clock.now, sleep=sleep, time=time.time),
    )
    return clock


def child_env(directory):
    env = {k: v for k, v in os.environ.items() if not k.startswith("BELA_SLOTS")}
    env.update(
        BELA_SLOTS_DIR=str(directory),
        BELA_SLOTS_TOTAL="4",
        BELA_SLOTS_MIN_FREE_MEM="0",
    )
    return env


def test_bare_unit_takes_a_machine_wide_slot(directory):
    unit = slots.take_unit()
    assert len(unit) == 1 and held(directory) == 1
    # The process is now a one-slot grant: nested work on this thread (and
    # its children) draws from it instead of waiting for another slot.
    assert os.environ["BELA_SLOTS"] == "1"
    nested = slots.take_unit()
    assert len(nested) == 0 and held(directory) == 1
    nested.release()
    assert os.environ["BELA_SLOTS"] == "1"
    unit.release()
    assert held(directory) == 0
    assert "BELA_SLOTS" not in os.environ and slots.UNIT_PID not in os.environ


def test_child_of_a_unit_holder_takes_no_slot(directory):
    probe = (
        f"import sys; sys.path.insert(0, {str(ROOT / 'just')!r}); import slots\n"
        "with slots.allot(None) as k:\n"
        "    unit = slots.take_unit()\n"
        "    machine = slots._locked(slots.DIR, slots._slot_names(4))\n"
        "    print(k, len(unit), len(machine))\n"
    )
    with slots.unit():
        grant = {k: v for k, v in os.environ.items() if k.startswith("BELA_SLOTS")}
        env = dict(child_env(directory), **grant)
        out = subprocess.run(
            [sys.executable, "-c", probe],
            env=env,
            capture_output=True,
            text=True,
            check=True,
            timeout=30,
        ).stdout.split()
    # A one-slot grant, served from a private pool; still one machine slot.
    assert out == ["1", "1", "1"]


def test_grant_without_a_pool_gets_one_of_its_size(
    directory, monkeypatch, polling_clock
):
    monkeypatch.setenv("BELA_SLOTS", "2")  # inherited, no BELA_SLOTS_LOCAL
    with slots.allot(None) as k:
        assert k == 2 and os.environ.get("BELA_SLOTS_LOCAL")
        units = [slots.take_unit() for _ in range(2)]
        blocked, retry = threading.Event(), threading.Event()

        def before_retry():
            blocked.set()
            assert retry.wait(10)

        polling_clock.on_sleep = before_retry
        try:
            assert [len(unit) for unit in units] == [1, 1]
            with ThreadPoolExecutor(max_workers=1) as executor:
                third = executor.submit(slots.take_unit)
                try:
                    assert blocked.wait(10) and not third.done()
                finally:
                    units[0].release()
                    retry.set()
                unit = third.result(timeout=10)
                try:
                    assert len(unit) == 1
                finally:
                    unit.release()
        finally:
            for unit in units:
                unit.release()
    assert "BELA_SLOTS_LOCAL" not in os.environ
    assert held(directory) == 0  # never a machine-wide slot


@pytest.mark.parametrize("build", [False, True], ids=["ordinary", "build"])
@pytest.mark.parametrize("low_memory", [False, True], ids=["memory-ok", "memory-low"])
def test_cpu_pressure_does_not_delay_admission_but_low_memory_does(
    directory, monkeypatch, polling_clock, capsys, build, low_memory
):
    monkeypatch.setattr(os, "getloadavg", lambda: (123.0, 100.0, 80.0), raising=False)
    # Inject the low-idle reading the discarded Mach-based policy would see.
    monkeypatch.setattr(
        slots, "_slots_cpu", SimpleNamespace(macos_idle=lambda: 0.01), raising=False
    )
    monkeypatch.setattr(slots, "MACOS", True, raising=False)
    monkeypatch.setattr(slots._slots_build, "DIR", directory / "build")
    blocked = low_memory
    monkeypatch.setattr(slots, "_memory_low", lambda: blocked)

    def reclaim_memory():
        nonlocal blocked
        assert blocked and held(directory) == 0
        blocked = False

    polling_clock.on_sleep = reclaim_memory

    @contextmanager
    def grant():
        if build:
            with slots.build_allot(1, "compile") as (jobs, _):
                yield jobs
        else:
            with slots.allot(1, "test") as jobs:
                yield jobs

    with grant() as jobs:
        assert jobs == 1
        assert polling_clock.now == int(low_memory)
    assert ("waiting for available memory" in capsys.readouterr().err) is low_memory


def test_memory_backstop_gives_up_after_its_patience(
    directory, monkeypatch, polling_clock
):
    monkeypatch.setattr(slots, "MEM_PATIENCE", 0.2)
    monkeypatch.setattr(slots, "_memory_low", lambda: True)
    got = slots.acquire(2)
    try:
        assert len(got) == 2 and slots.MEM_PATIENCE <= polling_clock.now < 5
    finally:
        got.release()


def test_elastic_allotment_does_not_grow_under_memory_pressure(directory, monkeypatch):
    monkeypatch.setattr(os, "getloadavg", lambda: (123.0, 100.0, 80.0), raising=False)
    monkeypatch.setattr(slots, "GROW_SECONDS", 0.001)
    monkeypatch.setattr(slots, "PATIENCE", 0.01)
    armed = threading.Event()
    checked_under_pressure = threading.Event()
    grew = threading.Event()
    resize = slots._Elastic.resize

    def observed_resize(elastic):
        check = armed.is_set()
        resize(elastic)
        if check:
            checked_under_pressure.set()
        if slots._capacity(elastic.local, 0) == 4:
            grew.set()

    monkeypatch.setattr(slots._Elastic, "resize", observed_resize)
    other = slots.acquire(3)
    try:
        with slots.allot(4, elastic=True) as k:
            assert k == 1
            local = Path(os.environ["BELA_SLOTS_LOCAL"])
            monkeypatch.setattr(slots, "_memory_low", lambda: True)
            other.release()
            armed.set()
            assert checked_under_pressure.wait(10)
            assert slots._capacity(local, 0) == 1 and held(directory) == 1
            monkeypatch.setattr(slots, "_memory_low", lambda: False)
            assert grew.wait(10)
            assert slots._capacity(local, 0) == 4
    finally:
        other.release()
    assert held(directory) == 0


def test_status_shows_units_in_use(directory, capsys):
    with slots.allot(2, "my command") as k:
        assert k == 2
        with slots.unit():
            slots.status()
    out = capsys.readouterr().out
    assert "2/4 held" in out and "my command" in out and "holds 2" in out
    assert "workers: 1/2 unit(s)" in out
