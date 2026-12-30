"""Per-test hard timeouts: a test over its limit fails and the run goes on.

pytest's ``faulthandler_timeout`` only dumps stacks; the test keeps running
and an xdist run waits for it forever. Each test (setup, call and teardown
together) gets a limit: ``--test-timeout`` seconds (default 300), or its
``@pytest.mark.timeout(seconds)`` marker. Three stages, each independent of
the one before, so the run finishes whatever the test is stuck in:

1. Soft, at the limit: a watchdog thread records every thread's Python
   stack and raises ``TestTimeout`` in the test's thread. Python code (and
   Rust code that returns to Python) stops there and the test fails with
   that traceback; the worker keeps going. ``TestTimeout`` is not an
   ``Exception``, so ``except Exception`` and Hypothesis do not swallow it.
2. Hard, ``--test-timeout-grace`` seconds later (default 30): the test is
   still running, e.g. a native loop that holds the GIL or a blocking call.
   faulthandler's C thread (it needs no GIL) dumps every thread's stack
   into this worker's record file and ends the process. xdist reports the
   test failed (with the record's message and stacks, see
   ``pytest_handlecrashitem``), replaces the worker, and reschedules the
   rest of the file (``IndexedLoadFileScheduling.remove_node`` drops only
   the timed-out test, so it is not run again).
3. Backstop, ``BACKSTOP_SECONDS`` after that (an xdist run only): the
   controller kills the worker process itself, in case the stack dump never
   finishes.

Without xdist the hard stage ends the whole pytest process (after the dump),
which still ends the run. ``--test-timeout=0`` disables all of this (for a
debugger session); entering pdb cancels the current test's timers.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import ctypes
import faulthandler
import json
import math
import os
import shutil
import signal
import tempfile
import threading
import time
import traceback

import pytest

DEFAULT_SECONDS = 300.0
DEFAULT_GRACE = 30.0
BACKSTOP_SECONDS = 60.0
POLL_SECONDS = 1.0
DIR_KEY = "bela_timeout_dir"
MAX_DUMP_CHARS = 20000


class TestTimeout(BaseException):
    """Raised in a test's thread when it exceeds its limit (soft stage)."""

    __test__ = False  # not a test class, despite the name
    message = "test exceeded its time limit"

    def __init__(self, *args):
        super().__init__(*(args or (self.message,)))


def pytest_addoption(parser):
    group = parser.getgroup("bela-timeout", "per-test hard timeouts")
    group.addoption(
        "--test-timeout",
        type=float,
        default=None,
        help=(
            f"seconds a test may run before it fails (default {DEFAULT_SECONDS:g}, "
            "or BELA_TEST_TIMEOUT); @pytest.mark.timeout(s) overrides; 0 disables"
        ),
    )
    group.addoption(
        "--test-timeout-grace",
        type=float,
        default=None,
        help=(
            "seconds after the limit before a test that ignored the soft stop "
            f"is killed with its worker (default {DEFAULT_GRACE:g})"
        ),
    )


def _option(config, name, env, default):
    value = config.getoption(name)
    if value is None:
        value = float(os.environ.get(env) or default)
    if not math.isfinite(value) or value < 0:
        raise pytest.UsageError(f"{name} must be a non-negative number")
    return value


def pytest_configure(config):
    config.addinivalue_line(
        "markers",
        "timeout(seconds): this test's time limit, overriding --test-timeout "
        "(known-slow tests; see just/testing/pytest_hard_timeout.py)",
    )
    seconds = _option(config, "--test-timeout", "BELA_TEST_TIMEOUT", DEFAULT_SECONDS)
    grace = _option(
        config, "--test-timeout-grace", "BELA_TEST_TIMEOUT_GRACE", DEFAULT_GRACE
    )
    if seconds == 0:
        return
    workerinput = getattr(config, "workerinput", None)
    directory = (workerinput or {}).get(DIR_KEY)
    config.pluginmanager.register(
        Watchdog(seconds, grace, directory, workerinput), "bela-hard-timeout"
    )
    if workerinput is None:
        config.pluginmanager.register(Controller(), "bela-hard-timeout-controller")


def limit_of(item, default):
    marker = item.get_closest_marker("timeout")
    if marker is None:
        return default
    value = marker.args[0] if marker.args else marker.kwargs.get("seconds")
    if not isinstance(value, (int, float)) or value <= 0:
        raise pytest.UsageError(
            f"{item.nodeid}: @pytest.mark.timeout needs a positive number of seconds"
        )
    return float(value)


def _raise_in(thread_id, exc):
    """Raise `exc` (a class, or None to cancel) in thread `thread_id` at its
    next bytecode boundary."""
    return ctypes.pythonapi.PyThreadState_SetAsyncExc(
        ctypes.c_ulong(thread_id), ctypes.py_object(exc) if exc else None
    )


def python_stacks(skip=()):
    """Every thread's Python stack, as faulthandler would print it."""
    names = {t.ident: t.name for t in threading.enumerate()}
    lines = []
    for ident, frame in sys._current_frames().items():
        if ident in skip:
            continue
        lines.append(f"--- thread {names.get(ident, '?')} ({ident:#x}) ---")
        lines.extend(line.rstrip("\n") for line in traceback.format_stack(frame))
    return "\n".join(lines)


class Watchdog:
    """The soft and hard stages around each test (worker or serial run)."""

    def __init__(self, seconds, grace, directory, workerinput):
        self.seconds = seconds
        self.grace = grace
        self.lock = threading.Lock()
        self.running = None  # (nodeid, limit, thread id) of the armed test
        self.deadline = math.inf  # its soft stop, on the monotonic clock
        self.wakes = math.inf  # when the watching thread looks next
        self.earlier = threading.Event()
        self.thread = None
        self.fired = {}  # nodeid -> stacks at the soft stop
        self.record = None
        if directory and workerinput:
            path = os.path.join(directory, workerinput.get("workerid", "worker"))
            self.record = open(path, "w+b", buffering=0)  # noqa: SIM115 - closed at unconfigure
            self.dump = self.record
        else:
            # A descriptor of its own: pytest's capture replaces sys.stderr
            # and fd 2 during a test, and faulthandler writes from C.
            try:
                self.dump = os.fdopen(os.dup(2), "w")
            except OSError:
                self.dump = sys.__stderr__

    @pytest.hookimpl(hookwrapper=True, tryfirst=True)
    def pytest_runtest_protocol(self, item, nextitem):
        # The outer protocol can wait for a CPU slot before it starts a test.
        # Keep this hook only as cleanup if the protocol aborts before teardown.
        try:
            yield
        finally:
            self.disarm()

    @pytest.hookimpl(hookwrapper=True, tryfirst=True)
    def pytest_runtest_setup(self, item):
        self.arm(item.nodeid, limit_of(item, self.seconds))
        yield

    @pytest.hookimpl(hookwrapper=True, tryfirst=True)
    def pytest_runtest_teardown(self, item):
        try:
            yield
        finally:
            self.disarm()

    def arm(self, nodeid, limit):
        if self.record is not None:
            header = {
                "pid": os.getpid(),
                "nodeid": nodeid,
                "limit": limit,
                "grace": self.grace,
                "kill_at": time.time() + limit + self.grace + BACKSTOP_SECONDS,
            }
            fd = self.record.fileno()
            os.ftruncate(fd, 0)
            os.lseek(fd, 0, os.SEEK_SET)
            os.write(fd, (json.dumps(header) + "\n").encode())
        with self.lock:
            self.running = (nodeid, limit, threading.get_ident())
            self.deadline = time.monotonic() + limit
            early = self.deadline < self.wakes
        if self.thread is None:
            self.thread = threading.Thread(
                target=self.watch, name="bela-soft-timeout", daemon=True
            )
            self.thread.start()
        elif early:
            self.earlier.set()
        faulthandler.dump_traceback_later(limit + self.grace, exit=True, file=self.dump)

    def disarm(self):
        if self.running is None:
            return
        faulthandler.cancel_dump_traceback_later()
        with self.lock:
            running, self.running, self.deadline = self.running, None, math.inf
            if running and running[0] in self.fired:
                # A soft stop not yet delivered must not hit the next test.
                _raise_in(running[2], None)
        if self.record is not None:
            os.ftruncate(self.record.fileno(), 0)

    def watch(self):
        """One thread for all tests: starting one per test took longer than
        many a test. It sleeps until the deadline it last saw; a later test
        that ends sooner wakes it."""
        while True:
            with self.lock:
                self.earlier.clear()
                now = time.monotonic()
                due = self.running is not None and self.deadline <= now
                if due:
                    self.deadline = math.inf
                    self.soft_stop()
                # No deadline: look again as if a test with the usual limit
                # started now. An earlier one sets the event.
                self.wakes = min(self.deadline, now + self.seconds)
            self.earlier.wait(max(0.0, self.wakes - now))

    def soft_stop(self):
        """End the running test (the lock is held)."""
        if self.running is not None:
            nodeid, limit, thread_id = self.running
            self.fired[nodeid] = python_stacks(skip={threading.get_ident()})
            TestTimeout.message = (
                f"Timeout: {nodeid} exceeded its {limit:g} s limit "
                "(raise it with @pytest.mark.timeout(seconds) only for a test "
                "known to be slow)"
            )
            _raise_in(thread_id, TestTimeout)

    @pytest.hookimpl(hookwrapper=True)
    def pytest_runtest_makereport(self, item, call):
        outcome = yield
        stacks = self.fired.get(item.nodeid)
        if stacks is None:
            return
        report = outcome.get_result()
        excinfo = call.excinfo
        if report.failed and excinfo is not None and excinfo.errisinstance(TestTimeout):
            report.sections.append(
                ("Timeout: every thread's stack at the limit", stacks)
            )
        if call.when == "teardown":
            self.fired.pop(item.nodeid, None)

    def pytest_enter_pdb(self):
        self.disarm()

    def pytest_unconfigure(self, config):
        if self.dump not in (None, sys.__stderr__):
            self.dump.close()
        self.dump = self.record = None


def read_record(path):
    """(header, dump text) of a worker's record file, or (None, '')."""
    try:
        text = Path(path).read_text(encoding="utf-8", errors="replace")
    except OSError:
        return None, ""
    first, _, rest = text.partition("\n")
    try:
        header = json.loads(first)
    except ValueError:
        return None, ""
    return header, rest


def crash_message(header, dump):
    dump = dump.strip()
    if len(dump) > MAX_DUMP_CHARS:
        dump = "...\n" + dump[-MAX_DUMP_CHARS:]
    return (
        f"Hard timeout: {header['nodeid']} exceeded its {header['limit']:g} s "
        f"limit and ignored the soft stop for {header['grace']:g} s more "
        "(a native loop or blocking call), so its worker was terminated and "
        "replaced; the file's remaining tests were rescheduled.\n"
        "Every thread's stack when it was terminated:\n" + (dump or "(no dump)")
    )


class Controller:
    """xdist controller: record directory, backstop kill, crash messages."""

    def __init__(self):
        self.directory = None
        self.stop = threading.Event()
        self.thread = None
        self.killed = set()

    @pytest.hookimpl(optionalhook=True)
    def pytest_configure_node(self, node):
        if self.directory is None:
            self.directory = tempfile.mkdtemp(prefix="bela-test-timeouts-")
            self.thread = threading.Thread(
                target=self.watch, name="bela-timeout-backstop", daemon=True
            )
            self.thread.start()
        node.workerinput[DIR_KEY] = self.directory

    @pytest.hookimpl(optionalhook=True)
    def pytest_xdist_make_scheduler(self, config, log):
        if config.getoption("dist", default=None) == "loadfile":
            from just.testing.pytest_scheduler import IndexedLoadFileScheduling

            return IndexedLoadFileScheduling(config, log)
        return None

    def watch(self):
        while not self.stop.wait(POLL_SECONDS):
            self.backstop(time.time())

    def backstop(self, now):
        try:
            names = os.listdir(self.directory)
        except OSError:
            return
        for name in names:
            header, _ = read_record(os.path.join(self.directory, name))
            if header is None or now < header.get("kill_at", now + 1):
                continue
            key = (header["pid"], header["nodeid"])
            if key in self.killed:
                continue
            self.killed.add(key)
            try:
                os.kill(header["pid"], getattr(signal, "SIGKILL", signal.SIGTERM))
            except OSError:
                pass

    @pytest.hookimpl(optionalhook=True)
    def pytest_handlecrashitem(self, crashitem, report, sched):
        node = getattr(report, "node", None)
        if self.directory is None or node is None:
            return
        workerid = node.workerinput.get("workerid", "worker")
        header, dump = read_record(os.path.join(self.directory, workerid))
        if header is None or header.get("nodeid") != crashitem:
            return
        # faulthandler's hard-stage dump starts "Timeout (h:mm:ss)!"; a
        # backstop kill has none. Any other crash keeps xdist's message.
        killed = (header.get("pid"), crashitem) in self.killed
        if killed or dump.lstrip().startswith("Timeout ("):
            report.longrepr = crash_message(header, dump)

    def pytest_unconfigure(self, config):
        self.stop.set()
        if self.thread is not None:
            self.thread.join(5)
        if self.directory is not None:
            shutil.rmtree(self.directory, ignore_errors=True)
