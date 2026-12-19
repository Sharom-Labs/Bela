"""Portable process and timer helpers for the tooling (macOS, Linux, Windows).

Import as ``from just.runtime.portable import ...`` (the repository root is on
``sys.path`` for every tooling entry point). The POSIX paths are the original
mechanisms (``setitimer``, process groups, ``getrusage``); the Windows paths sit
beside them and are chosen by feature, not by a hard-coded OS test, so a test
can force either branch.

- ``group_popen_kwargs()``: ``Popen`` arguments that put a child in its own
  process group (POSIX session, Windows process group) so Ctrl-C reaches only
  the parent and the whole tree can be killed.
- ``kill_tree(proc)``: kill a child and its descendants.
- ``pid_alive(pid)``: is a process running (never ``os.kill(pid, 0)`` on
  Windows, where signal 0 terminates the process).
- ``deadline(seconds, exc)``: interrupt the running code with ``exc`` after a
  wall-clock limit: ``setitimer`` when available on the main thread, else a
  watchdog thread that raises asynchronously in the target thread (it takes
  effect between bytecodes, so it cannot interrupt a long native call).
- ``run_cpu(command, **kwargs)``: ``subprocess.run`` plus the child's CPU time.
- ``kill_on_close_job()`` / ``assign_to_job(job, proc)``: a Windows Job Object
  that kills its processes when the creating process exits (parent death
  without a watcher process).
"""

from __future__ import annotations

import contextlib
import ctypes
import functools
import os
import signal
import subprocess
import threading
import time

HAS_ITIMER = hasattr(signal, "setitimer")
HAS_FORK = hasattr(os, "fork")
_WINDOWS = os.name == "nt"


def group_popen_kwargs(*, windows: bool | None = None) -> dict:
    """``Popen`` keyword arguments that start the child in its own group."""
    if _WINDOWS if windows is None else windows:
        return {"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP}  # type: ignore[attr-defined]
    return {"start_new_session": True}


def kill_tree(proc: subprocess.Popen, *, windows: bool | None = None) -> None:
    """Kill ``proc`` and its descendants (best effort), without waiting."""
    if proc.poll() is not None:
        return
    if _WINDOWS if windows is None else windows:
        # taskkill walks the tree; fall back to the plain kill if it is absent.
        try:
            subprocess.run(
                ["taskkill", "/F", "/T", "/PID", str(proc.pid)],
                capture_output=True,
                check=False,
                timeout=30,
            )
        except (OSError, subprocess.SubprocessError):
            pass
    else:
        try:
            # Only a group we created (the child leads it): never our own.
            if os.getpgid(proc.pid) == proc.pid:
                os.killpg(proc.pid, signal.SIGKILL)
        except (OSError, AttributeError):
            pass
    with contextlib.suppress(OSError):
        proc.kill()


def pid_alive(pid: int, *, windows: bool | None = None) -> bool:
    """Whether process ``pid`` is running, without signalling it."""
    if _WINDOWS if windows is None else windows:
        kernel32 = ctypes.windll.kernel32  # type: ignore[attr-defined]
        handle = kernel32.OpenProcess(0x1000, False, pid)  # QUERY_LIMITED_INFORMATION
        if not handle:
            return False
        try:
            code = ctypes.c_ulong()
            if not kernel32.GetExitCodeProcess(handle, ctypes.byref(code)):
                return True
            return code.value == 259  # STILL_ACTIVE
        finally:
            kernel32.CloseHandle(handle)
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except OSError:  # PermissionError: it exists
        return True
    return True


@contextlib.contextmanager
def deadline(seconds: float, exc: type[BaseException] = TimeoutError, *, thread: bool | None = None):
    """Raise ``exc`` in the calling thread after ``seconds`` of wall time.

    ``seconds`` of 0 or None means no limit. ``thread=True`` forces the
    watchdog-thread mechanism (the Windows path); the default uses
    ``setitimer`` where it exists and the caller is the main thread.
    """
    if not seconds:
        yield
        return
    use_thread = thread
    if use_thread is None:
        use_thread = not (HAS_ITIMER and threading.current_thread() is threading.main_thread())
    if not use_thread:

        def expire(*_):
            raise exc(f"exceeded {seconds:g} s")

        previous = signal.signal(signal.SIGALRM, expire)
        signal.setitimer(signal.ITIMER_REAL, seconds)
        try:
            yield
        finally:
            signal.setitimer(signal.ITIMER_REAL, 0)
            signal.signal(signal.SIGALRM, previous)
        return

    target = threading.get_ident()
    done = threading.Event()

    def watchdog():
        if not done.wait(seconds):
            ctypes.pythonapi.PyThreadState_SetAsyncExc(
                ctypes.c_ulong(target), ctypes.py_object(exc)
            )

    thread_obj = threading.Thread(target=watchdog, daemon=True)
    thread_obj.start()
    try:
        yield
    finally:
        done.set()
        thread_obj.join()


_alarm_timer: threading.Timer | None = None


def alarm(seconds: float, exc: type[BaseException] = TimeoutError) -> None:
    """``signal.alarm`` that also exists on Windows: raise ``exc`` in the
    calling (main) thread after ``seconds``; ``alarm(0)`` cancels. An existing
    Python SIGALRM handler is kept (its exception wins). Uses
    ``setitimer`` where available, else a timer thread (see ``deadline``)."""
    global _alarm_timer
    if HAS_ITIMER:
        if seconds and not callable(signal.getsignal(signal.SIGALRM)):
            # keep a handler the caller installed (it may add a message)
            def expire(*_):
                raise exc()

            signal.signal(signal.SIGALRM, expire)
        signal.setitimer(signal.ITIMER_REAL, seconds)
        return
    if _alarm_timer is not None:
        _alarm_timer.cancel()
        _alarm_timer = None
    if seconds:
        target = threading.get_ident()
        _alarm_timer = threading.Timer(
            seconds,
            lambda: ctypes.pythonapi.PyThreadState_SetAsyncExc(
                ctypes.c_ulong(target), ctypes.py_object(exc)
            ),
        )
        _alarm_timer.daemon = True
        _alarm_timer.start()


def _windows_cpu(proc: subprocess.Popen) -> float:
    """User plus kernel seconds of an exited child (Windows ``GetProcessTimes``)."""
    from ctypes import wintypes

    times = [wintypes.FILETIME() for _ in range(4)]
    ok = ctypes.windll.kernel32.GetProcessTimes(  # type: ignore[attr-defined]
        wintypes.HANDLE(int(proc._handle)),  # type: ignore[attr-defined]
        *(ctypes.byref(t) for t in times),
    )
    if not ok:
        return float("nan")
    ticks = sum((t.dwHighDateTime << 32) | t.dwLowDateTime for t in times[2:])
    return ticks / 1e7


def run_cpu(command, *, windows: bool | None = None, **kwargs) -> tuple[subprocess.CompletedProcess, float]:
    """``subprocess.run(command, **kwargs)`` and the CPU seconds the child used.

    On POSIX this is the ``RUSAGE_CHILDREN`` delta (so it also counts any
    other child reaped meanwhile, as the callers always accepted); on Windows
    the exited process's own times.
    """
    if _WINDOWS if windows is None else windows:
        check = kwargs.pop("check", False)
        timeout = kwargs.pop("timeout", None)
        capture = kwargs.pop("capture_output", False)
        if capture:
            kwargs["stdout"] = kwargs["stderr"] = subprocess.PIPE
        with subprocess.Popen(command, **kwargs) as proc:
            try:
                out, err = proc.communicate(timeout=timeout)
            except subprocess.TimeoutExpired:
                kill_tree(proc, windows=True)
                proc.communicate()
                raise
            cpu = _windows_cpu(proc)
            result = subprocess.CompletedProcess(command, proc.returncode, out, err)
        if check:
            result.check_returncode()
        return result, cpu
    import resource

    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    result = subprocess.run(command, **kwargs)
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    return result, (after.ru_utime - before.ru_utime) + (after.ru_stime - before.ru_stime)


def monotonic_sleep_until(predicate, timeout: float, step: float = 0.05) -> bool:
    """Poll ``predicate`` until true or ``timeout`` seconds pass."""
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if predicate():
            return True
        time.sleep(step)
    return bool(predicate())


# ------------------------------------------------ Windows kill-on-close job

JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE = 0x2000
JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS = 9  # JobObjectExtendedLimitInformation


class _BasicLimit(ctypes.Structure):
    _fields_ = [  # JOBOBJECT_BASIC_LIMIT_INFORMATION
        ("PerProcessUserTimeLimit", ctypes.c_int64),
        ("PerJobUserTimeLimit", ctypes.c_int64),
        ("LimitFlags", ctypes.c_uint32),
        ("MinimumWorkingSetSize", ctypes.c_size_t),
        ("MaximumWorkingSetSize", ctypes.c_size_t),
        ("ActiveProcessLimit", ctypes.c_uint32),
        ("Affinity", ctypes.c_size_t),
        ("PriorityClass", ctypes.c_uint32),
        ("SchedulingClass", ctypes.c_uint32),
    ]


class _IoCounters(ctypes.Structure):
    _fields_ = [
        (name, ctypes.c_uint64)
        for name in (
            "ReadOperationCount",
            "WriteOperationCount",
            "OtherOperationCount",
            "ReadTransferCount",
            "WriteTransferCount",
            "OtherTransferCount",
        )
    ]


class _ExtendedLimit(ctypes.Structure):
    _fields_ = [  # JOBOBJECT_EXTENDED_LIMIT_INFORMATION
        ("BasicLimitInformation", _BasicLimit),
        ("IoInfo", _IoCounters),
        ("ProcessMemoryLimit", ctypes.c_size_t),
        ("JobMemoryLimit", ctypes.c_size_t),
        ("PeakProcessMemoryUsed", ctypes.c_size_t),
        ("PeakJobMemoryUsed", ctypes.c_size_t),
    ]


@functools.cache
def _kernel32():
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)  # type: ignore[attr-defined]
    handle = ctypes.c_void_p
    kernel32.CreateJobObjectW.argtypes = [ctypes.c_void_p, ctypes.c_wchar_p]
    kernel32.CreateJobObjectW.restype = handle
    kernel32.SetInformationJobObject.argtypes = [
        handle,
        ctypes.c_int,
        ctypes.c_void_p,
        ctypes.c_uint32,
    ]
    kernel32.SetInformationJobObject.restype = ctypes.c_int
    kernel32.AssignProcessToJobObject.argtypes = [handle, handle]
    kernel32.AssignProcessToJobObject.restype = ctypes.c_int
    kernel32.CloseHandle.argtypes = [handle]
    kernel32.CloseHandle.restype = ctypes.c_int
    return kernel32


def kill_on_close_job(*, kernel32=None) -> int | None:
    """A new Job Object whose processes die when its last handle closes, or
    None where that is unavailable (not Windows, or the call failed).

    The handle is not inheritable, so only the creating process holds it:
    keep it open for that process's lifetime, and Windows closes it (killing
    the job's processes) however the process ends, even by TerminateProcess.
    """
    if kernel32 is None:
        if not _WINDOWS:
            return None
        try:
            kernel32 = _kernel32()
        except (AttributeError, OSError):
            return None
    job = kernel32.CreateJobObjectW(None, None)
    if not job:
        return None
    info = _ExtendedLimit()
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
    if not kernel32.SetInformationJobObject(
        job,
        JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS,
        ctypes.byref(info),
        ctypes.sizeof(info),
    ):
        kernel32.CloseHandle(job)
        return None
    return job


def assign_to_job(job: int, proc: subprocess.Popen, *, kernel32=None) -> bool:
    """Put a started child in ``job``; False if Windows refused (e.g. an old
    Windows where the parent's own job forbids nesting)."""
    handle = getattr(proc, "_handle", None)
    if not job or handle is None:
        return False
    if kernel32 is None:
        try:
            kernel32 = _kernel32()
        except (AttributeError, OSError):
            return False
    return bool(kernel32.AssignProcessToJobObject(job, int(handle)))
