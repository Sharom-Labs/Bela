"""The portable process and timer helpers, with both branches forced where the
host allows (the Windows-only calls are exercised by a CI runner there)."""

import os
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))

import pytest

from just.runtime import portable


class Stop(Exception):
    pass


@pytest.mark.parametrize("thread", [False, True])
def test_deadline_interrupts_python_loop(thread):
    if thread is False and not portable.HAS_ITIMER:
        pytest.skip("no setitimer here")
    start = time.perf_counter()
    with pytest.raises(Stop):
        with portable.deadline(0.2, Stop, thread=thread):
            while True:
                sum(range(1000))
    assert time.perf_counter() - start < 5


@pytest.mark.parametrize("thread", [False, True])
def test_deadline_quiet_when_not_expired(thread):
    if thread is False and not portable.HAS_ITIMER:
        pytest.skip("no setitimer here")
    with portable.deadline(5, Stop, thread=thread):
        pass
    time.sleep(0.05)  # nothing fires afterwards


def test_deadline_zero_is_no_limit():
    with portable.deadline(0, Stop):
        pass
    with portable.deadline(None, Stop):
        pass


def test_group_kwargs_both_platforms():
    assert portable.group_popen_kwargs(windows=False) == {"start_new_session": True}
    if os.name == "nt":
        assert "creationflags" in portable.group_popen_kwargs(windows=True)


@pytest.mark.skipif(os.name == "nt", reason="POSIX tree kill")
def test_kill_tree_posix_kills_grandchild():
    code = (
        "import subprocess,sys,time;"
        "p=subprocess.Popen([sys.executable,'-c','import time;time.sleep(60)']);"
        "print(p.pid,flush=True);time.sleep(60)"
    )
    proc = subprocess.Popen(
        [sys.executable, "-c", code],
        stdout=subprocess.PIPE,
        text=True,
        **portable.group_popen_kwargs(),
    )
    grandchild = int(proc.stdout.readline())
    assert portable.pid_alive(grandchild)
    portable.kill_tree(proc)
    proc.wait(timeout=10)
    assert portable.monotonic_sleep_until(lambda: not portable.pid_alive(grandchild), 10)


def test_pid_alive_self_and_gone():
    assert portable.pid_alive(os.getpid())
    proc = subprocess.Popen([sys.executable, "-c", "pass"])
    proc.wait()
    assert portable.monotonic_sleep_until(lambda: not portable.pid_alive(proc.pid), 5)


@pytest.mark.skipif(os.name == "nt", reason="rusage branch")
def test_run_cpu_posix_measures_child():
    result, cpu = portable.run_cpu(
        [sys.executable, "-c", "sum(range(3_000_000)); print('x')"],
        capture_output=True,
        text=True,
        check=True,
    )
    assert result.stdout.strip() == "x"
    assert cpu > 0


@pytest.mark.parametrize("thread", [False, True])
def test_alarm_raises_and_cancels(thread, monkeypatch):
    if thread:
        monkeypatch.setattr(portable, "HAS_ITIMER", False)
    elif not portable.HAS_ITIMER:
        pytest.skip("no setitimer here")
    with pytest.raises(Stop):
        portable.alarm(0.2, Stop)
        while True:
            sum(range(1000))
    portable.alarm(0.3, Stop)
    portable.alarm(0)  # cancelled before it fires
    time.sleep(0.5)


def test_fuzz_watcher_exits_with_its_worker():
    """The no-fork watcher process ends once the worker it guards is gone."""
    from just.fuzzing import _fuzz_run

    gone = subprocess.Popen([sys.executable, "-c", "pass"])
    gone.wait()
    done = subprocess.run(
        [sys.executable, "-c", _fuzz_run._WATCHER, str(os.getpid()), str(gone.pid)],
        cwd=Path(__file__).resolve().parents[4],
        timeout=30,
        check=False,
    )
    assert done.returncode == 0


class FakeKernel32:
    """The kernel32 calls the Job Object helpers make, recorded."""

    def __init__(self, *, create=0x50, set_ok=1, assign_ok=1):
        self.calls = []
        self.create, self.set_ok, self.assign_ok = create, set_ok, assign_ok

    def CreateJobObjectW(self, attributes, name):
        self.calls.append(("create", attributes, name))
        return self.create

    def SetInformationJobObject(self, job, kind, info, size):
        limit = info._obj.BasicLimitInformation.LimitFlags
        self.calls.append(("set", job, kind, limit, size))
        return self.set_ok

    def AssignProcessToJobObject(self, job, process):
        self.calls.append(("assign", job, process))
        return self.assign_ok

    def CloseHandle(self, handle):
        self.calls.append(("close", handle))
        return 1


def test_kill_on_close_job_structure_layout():
    if portable.ctypes.sizeof(portable.ctypes.c_void_p) == 8:
        assert portable.ctypes.sizeof(portable._ExtendedLimit) == 144  # Win64 SDK
        assert portable._ExtendedLimit.IoInfo.offset == 64


def test_kill_on_close_job_sets_the_limit():
    k = FakeKernel32()
    assert portable.kill_on_close_job(kernel32=k) == 0x50
    size = portable.ctypes.sizeof(portable._ExtendedLimit)
    assert k.calls == [("create", None, None), ("set", 0x50, 9, 0x2000, size)]


def test_kill_on_close_job_failures_give_none():
    assert portable.kill_on_close_job(kernel32=FakeKernel32(create=0)) is None
    k = FakeKernel32(set_ok=0)
    assert portable.kill_on_close_job(kernel32=k) is None
    assert k.calls[-1] == ("close", 0x50)  # no leaked handle


@pytest.mark.skipif(os.name == "nt", reason="the non-Windows branch")
def test_kill_on_close_job_is_none_off_windows():
    assert portable.kill_on_close_job() is None


def test_assign_to_job_uses_the_process_handle():
    class Proc:
        _handle = 0x99

    k = FakeKernel32()
    assert portable.assign_to_job(0x50, Proc(), kernel32=k)
    assert k.calls == [("assign", 0x50, 0x99)]
    assert not portable.assign_to_job(0x50, Proc(), kernel32=FakeKernel32(assign_ok=0))
    assert not portable.assign_to_job(0x50, object(), kernel32=k)  # no handle
    assert not portable.assign_to_job(None, Proc(), kernel32=k)
