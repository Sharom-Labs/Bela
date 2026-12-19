"""The fuzzer's persistent worker pool (just/fuzzing/fuzz.py ``WorkerPool``)
and its drivers' process lifecycle (``_fuzz_run.Driver``), with fake worker
processes so the tests count every process the fuzzer would start."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json
import os
import queue
import subprocess
import threading
import time
from contextlib import nullcontext
from types import SimpleNamespace
from typing import ClassVar

import pytest

from just.fuzzing import _fuzz_run, fuzz


class Units:
    """``slots.take_unit`` over a fixed capacity, like a command's private
    pool: a take that cannot be granted within a second is a deadlock."""

    def __init__(self, capacity):
        self.free = threading.BoundedSemaphore(capacity)
        self.taken = 0
        self.released = 0

    def take_unit(self):
        if not self.free.acquire(timeout=1):
            raise AssertionError("worker slot never granted: pool deadlock")
        self.taken += 1
        units = self

        class Held:
            def release(self):
                units.released += 1
                units.free.release()

        return Held()


class FakeDriver:
    made: ClassVar[list] = []

    def __init__(self, timeout, env=None, *, self_check_budget=0):
        self.env, self.timeout = env, timeout
        self.closed = self.killed = False
        self.unblock = threading.Event()
        FakeDriver.made.append(self)

    def run(self, _cid, case, sides=("sympy", "sympy_bela")):
        if case == "block":
            self.unblock.wait(5)
        if case == "raise":
            raise RuntimeError("bug in a phase callback")
        out = ["ok", repr(case)]
        return {"sympy": out, "sympy_bela": out, "env": self.env}

    def kill(self):
        self.killed = True
        self.unblock.set()

    def close(self):
        self.closed = True
        self.unblock.set()


@pytest.fixture
def fake(monkeypatch):
    FakeDriver.made = []
    units = Units(2)
    monkeypatch.setattr(fuzz, "Driver", FakeDriver)
    monkeypatch.setattr(fuzz.slots, "take_unit", units.take_unit)
    return units


def run_case(driver, case):
    return driver.run(0, case)


def on_both_workers(pool):
    """Run a phase that occupies both workers (each takes its slot)."""
    both = threading.Barrier(2, timeout=5)

    def fn(driver, case):
        both.wait()
        return driver.run(0, case)

    return pool.run(["a", "b"], fn, timeout=1)


def test_fresh_env_phase_reuses_the_pool_slots(fake):
    """Confirmation's fresh-process phases run on the pool's own threads and
    slots: a second pool would wait forever for slots the first one holds."""
    env = dict(os.environ, PYTHONHASHSEED="1")
    with fuzz.WorkerPool(2) as pool:
        on_both_workers(pool)
        persistent = list(FakeDriver.made)
        out = fuzz.parallel(list("ab"), run_case, 2, timeout=1, env=env, pool=pool)
        assert [r["env"] for r in out] == [env, env]
        fresh = [d for d in FakeDriver.made if d not in persistent]
        assert fresh and all(d.env == env and d.closed for d in fresh)
        assert not any(d.closed for d in persistent)
        again = fuzz.parallel(list("cd"), run_case, 2, timeout=1, pool=pool)
        assert [r["env"] for r in again] == [None, None]
    assert all(d.closed for d in FakeDriver.made)
    assert fake.taken == fake.released == 2


def test_confirmation_phases_use_the_pool(fake):
    finding = {
        "minimal": {"op": "diff"},
        "sympy": ["ok", "x"],
        "sympy_bela": ["ok", "x"],
        "self_check": {},
    }
    args = type("Args", (), {"timeout": 1, "self_check_budget": 1})()
    with fuzz.WorkerPool(2) as pool:
        on_both_workers(pool)
        fuzz.confirm([dict(finding)], 2, 1, pool=pool)
        fuzz.confirm_self([dict(finding)], 2, args, pool=pool)
    assert fake.taken == fake.released == 2


def test_env_change_forces_a_new_persistent_driver(fake):
    with fuzz.WorkerPool(1) as pool:
        pool.run(["a"], run_case, timeout=1)
        first = FakeDriver.made[-1]
        out = pool.run(["b"], run_case, timeout=1, env={"X": "1"})
        assert out[0]["env"] == {"X": "1"} and first.closed
        second = FakeDriver.made[-1]
        pool.run(["c"], run_case, timeout=1, env={"X": "1"})
        assert FakeDriver.made[-1] is second and not second.closed


def test_a_failing_phase_stops_the_other_workers_promptly(fake):
    items = ["raise", "block", *"abcdefghij"]
    start = time.monotonic()
    with (
        pytest.raises(RuntimeError, match="phase callback"),
        fuzz.WorkerPool(2) as pool,
    ):
        pool.run(items, run_case, timeout=1)
    assert time.monotonic() - start < 3  # the blocked case was killed
    assert all(d.killed and d.closed for d in FakeDriver.made)
    assert fake.taken == fake.released


def test_abort_kills_running_workers_and_frees_slots(fake):
    pool = fuzz.WorkerPool(2)
    started = threading.Event()

    def fn(driver, case):
        started.set()
        return driver.run(0, case)

    runner = threading.Thread(target=lambda: pool.run(["block"], fn, timeout=1))
    runner.start()
    assert started.wait(2)
    start = time.monotonic()
    pool.close(abort=True)
    runner.join(5)
    assert time.monotonic() - start < 3
    assert FakeDriver.made[0].killed and FakeDriver.made[0].closed
    assert fake.taken == fake.released == 1
    with pytest.raises(RuntimeError, match="closed"):
        pool.run(["a"], fn, timeout=1)


def test_second_interrupt_aborts_through_the_pool(fake, monkeypatch):
    """A first Ctrl-C finishes running cases; a second one aborts at once."""
    calls = iter([KeyboardInterrupt, KeyboardInterrupt])
    clock = iter([0.0, 5.0])
    monkeypatch.setattr(fuzz, "_clock", lambda: next(clock))
    real_wait = fuzz.WorkerPool._wait

    def wait(self, futures):
        exc = next(calls, None)
        if exc is not None:
            raise exc
        return real_wait(self, futures)

    monkeypatch.setattr(fuzz.WorkerPool, "_wait", wait)
    fuzz.INTERRUPTED.clear()
    try:
        with pytest.raises(KeyboardInterrupt), fuzz.WorkerPool(2) as pool:
            pool.run(["block", "a"], run_case, timeout=1)
        assert fuzz.INTERRUPTED.is_set()
    finally:
        fuzz.INTERRUPTED.clear()
    assert all(d.killed and d.closed for d in FakeDriver.made)
    assert fake.taken == fake.released


# ----------------------------------------------- real drivers, fake processes


class FakeWorker:
    """A ``subprocess.Popen`` stand-in speaking the worker's JSON protocol.

    A case's ``fake`` key picks its behaviour on the ``sympy_bela`` side:
    ``crash`` (exit with a signal), ``hang`` (never answer), ``timeout``
    (report a soft timeout and exit, deferring pipe EOF to the test)."""

    def __init__(self, spawned, argv, **options):
        spawned.append(self)
        self.argv, self.options = argv, options
        self.env = options.get("env", {})
        self.pid = 4000 + len(spawned)
        self.returncode = None
        self._lines: queue.Queue = queue.Queue()
        self.stdout = iter(self._lines.get, None)
        self.stderr = iter(())
        self.stdin = self
        self._lines.put(json.dumps({"ready": True}) + "\n")

    def write(self, text):
        job = json.loads(text)
        mode = job["case"].get("fake")
        self._answer(job, mode)

    def _answer(self, job, mode):
        for side in job["sides"]:
            self._lines.put(json.dumps({"id": job["id"], "start": side}) + "\n")
            if side == "sympy_bela" and mode == "crash":
                self._exit(-11)
                return
            if side == "sympy_bela" and mode == "hang":
                return
            out = ["timeout"] if side == "sympy_bela" and mode == "timeout" else ["ok", side]
            msg = {"id": job["id"], "side": side, "out": out, "t": 0.0}
            self._lines.put(json.dumps(msg) + "\n")
            if out == ["timeout"]:
                self.returncode = 0
                return

    def flush(self):
        pass

    def _exit(self, code):
        if self.returncode is None:
            self.returncode = code
            self._lines.put(None)

    def close(self):  # the driver closing stdin: the worker exits normally
        self._exit(0)

    def kill(self):
        self._exit(-9)

    def wait(self, timeout=None):
        return self.returncode

    def poll(self):
        return self.returncode


@pytest.fixture
def spawned(monkeypatch):
    """Every process the driver side starts; nothing real is ever started."""
    started: list = []
    monkeypatch.setattr(
        _fuzz_run.subprocess,
        "Popen",
        lambda argv, **options: FakeWorker(started, argv, **options),
    )

    def no_process(*args, **kwargs):
        raise AssertionError(f"unexpected process: {args}")

    monkeypatch.setattr(_fuzz_run.subprocess, "run", no_process)
    monkeypatch.setattr(_fuzz_run, "_spawn_watcher", no_process)
    monkeypatch.setattr(_fuzz_run, "project_python", lambda: sys.executable)
    monkeypatch.setattr(_fuzz_run, "GRACE", 0.05)
    monkeypatch.setattr(fuzz.slots, "take_unit", Units(4).take_unit)
    return started


def case(i, fake=None):
    c = {"kind": "expr", "desc": ["int", i], "op": "srepr", "arg": None}
    return {**c, "fake": fake} if fake else c


def test_normal_cases_across_phases_start_one_process_per_worker(spawned):
    with fuzz.WorkerPool(2) as pool:
        campaign = pool.run([case(i) for i in range(40)], fuzz._run_case, timeout=1)
        assert len(spawned) <= 2
        workers = list(spawned)
        minimize = pool.run([case(i) for i in range(10)], fuzz._run_case, timeout=1)
        refute = pool.run(
            [case(i) for i in range(10)],
            lambda d, c: d.run(0, c, sides=("sympy_bela",)),
            timeout=1,
        )
        assert spawned == workers  # no new process in any later phase
    assert all(r["sympy_bela"] == ["ok", "sympy_bela"] for r in campaign + minimize + refute)
    assert all(p.returncode is not None for p in spawned)  # closed on exit


def test_crash_and_hang_restart_only_that_worker(spawned, monkeypatch):
    # The fake has no stderr to drain after a crash. The queue's timeout
    # for the non-answering worker still uses the real monotonic clock.
    def drain_delay(delay):
        assert delay == 0.05

    monkeypatch.setattr(
        _fuzz_run, "time", SimpleNamespace(monotonic=time.monotonic, sleep=drain_delay)
    )
    monkeypatch.setattr(_fuzz_run, "GRACE", 0.005)
    cases = [case(0), case(1, "crash"), case(2), case(3, "hang"), case(4)]
    with fuzz.WorkerPool(1) as pool:
        out = pool.run(cases, fuzz._run_case, timeout=0.05)
        assert len(spawned) == 3  # the first worker and one restart per failure
        assert out[1]["sympy_bela"][:2] == ["crash", -11]
        assert out[3]["sympy_bela"] == ["timeout"]
        assert out[0]["sympy_bela"] == out[2]["sympy_bela"] == out[4]["sympy_bela"] == ["ok", "sympy_bela"]
        pool.run([case(5), case(6)], fuzz._run_case, timeout=0.05)
        assert len(spawned) == 3
    assert spawned[0].returncode == -11 and spawned[1].returncode == -9


def test_an_exited_workers_late_pipe_end_is_not_the_next_cases_crash(
    spawned, monkeypatch
):
    """The old worker's end of output, read after its replacement started,
    belongs to the old worker: not a failed start or a crash of the next case."""
    old_eof = threading.Event()
    write = FakeWorker.write

    def observe_old_queue(driver, item):
        result = fuzz._run_case(driver, item)
        put = driver.lines.put

        def observe(line):
            put(line)
            if line is None:
                old_eof.set()

        monkeypatch.setattr(driver.lines, "put", observe)
        return result

    def write_after_old_eof(worker, text):
        assert worker is spawned[1]
        spawned[0]._lines.put(None)
        assert old_eof.wait(5)
        write(worker, text)

    with fuzz.WorkerPool(1) as pool:
        [timed_out] = pool.run([case(0, "timeout")], observe_old_queue, timeout=1)
        try:
            assert timed_out["sympy_bela"] == ["timeout"]
            monkeypatch.setattr(FakeWorker, "write", write_after_old_eof)
            [next_case] = pool.run([case(1)], fuzz._run_case, timeout=1)
            assert next_case["sympy_bela"] == ["ok", "sympy_bela"]
        finally:
            if not old_eof.is_set():
                spawned[0]._lines.put(None)
    assert len(spawned) == 2


def test_a_crash_does_not_stop_the_other_workers(spawned):
    cases = [case(i, "crash" if i == 3 else None) for i in range(30)]
    with fuzz.WorkerPool(2) as pool:
        out = pool.run(cases, fuzz._run_case, timeout=1)
    assert all(r is not None for r in out)
    assert out[3]["sympy_bela"][0] == "crash"
    assert all(r["sympy_bela"] == ["ok", "sympy_bela"] for i, r in enumerate(out) if i != 3)
    assert 2 <= len(spawned) <= 3


# --------------------------------------------------- Windows parent death


def test_windows_workers_join_a_kill_on_close_job(spawned, monkeypatch):
    jobs, assigned = [], []
    monkeypatch.setattr(_fuzz_run, "_WINDOWS", True)
    monkeypatch.setattr(subprocess, "CREATE_NEW_PROCESS_GROUP", 0x200, raising=False)
    monkeypatch.setattr(_fuzz_run, "_JOB", None)
    monkeypatch.setattr(
        _fuzz_run, "kill_on_close_job", lambda: jobs.append("job") or 77
    )
    monkeypatch.setattr(
        _fuzz_run,
        "assign_to_job",
        lambda job, proc: assigned.append((job, proc.pid)) or True,
    )
    with fuzz.WorkerPool(2) as pool:
        pool.run([case(i) for i in range(20)], fuzz._run_case, timeout=1)
        pool.run([case(0, "crash"), case(1)], fuzz._run_case, timeout=1)
    assert jobs == ["job"]  # one job for the whole driver
    assert assigned == [(77, p.pid) for p in spawned]
    assert all(p.env[_fuzz_run.JOB_ENV] == "1" for p in spawned)
    assert all(p.options["creationflags"] == 0x200 for p in spawned)


def test_windows_falls_back_to_a_watcher_when_assignment_fails(spawned, monkeypatch):
    watchers = []
    monkeypatch.setattr(_fuzz_run, "_WINDOWS", True)
    monkeypatch.setattr(subprocess, "CREATE_NEW_PROCESS_GROUP", 0x200, raising=False)
    monkeypatch.setattr(_fuzz_run, "_JOB", None)
    monkeypatch.setattr(_fuzz_run, "kill_on_close_job", lambda: 77)
    monkeypatch.setattr(_fuzz_run, "assign_to_job", lambda job, proc: False)
    monkeypatch.setattr(
        _fuzz_run, "_spawn_watcher", lambda driver, me: watchers.append((driver, me))
    )
    driver = _fuzz_run.Driver(timeout=1)
    try:
        assert driver.run(0, case(0))["sympy_bela"] == ["ok", "sympy_bela"]
    finally:
        driver.close()
    assert watchers == [(os.getpid(), spawned[0].pid)]


def test_windows_without_a_job_lets_the_worker_watch(spawned, monkeypatch):
    monkeypatch.setattr(_fuzz_run, "_WINDOWS", True)
    monkeypatch.setattr(subprocess, "CREATE_NEW_PROCESS_GROUP", 0x200, raising=False)
    monkeypatch.setattr(_fuzz_run, "_JOB", None)
    monkeypatch.setattr(_fuzz_run, "kill_on_close_job", lambda: None)
    driver = _fuzz_run.Driver(timeout=1)
    try:
        driver.run(0, case(0))
    finally:
        driver.close()
    assert _fuzz_run.JOB_ENV not in spawned[0].env


@pytest.mark.parametrize("in_job", [True, False])
def test_no_fork_worker_watches_only_outside_a_job(monkeypatch, in_job):
    watchers = []
    monkeypatch.delattr(os, "fork", raising=False)
    if in_job:
        monkeypatch.setenv(_fuzz_run.JOB_ENV, "1")
    else:
        monkeypatch.delenv(_fuzz_run.JOB_ENV, raising=False)
    monkeypatch.setattr(
        _fuzz_run, "_spawn_watcher", lambda driver, me: watchers.append(me)
    )
    _fuzz_run._watch_driver()
    assert watchers == ([] if in_job else [os.getpid()])
    assert _fuzz_run.JOB_ENV not in os.environ  # not inherited further


# ------------------------------------------------------------ continuous


class FakeReferee:
    made: ClassVar[list] = []

    def __init__(self, timeout=20.0):
        self.closed = False
        FakeReferee.made.append(self)

    def judge(self, case, sympy_out, bela_out):
        return {"verdict": "equivalent"}

    def close(self):
        self.closed = True


def test_attach_keeps_a_referee_it_was_given(monkeypatch):
    from just.referee import _referee_hook

    monkeypatch.setattr(_referee_hook, "available", lambda: True)
    monkeypatch.setattr(_referee_hook, "Referee", FakeReferee)
    FakeReferee.made = []
    given = FakeReferee()
    finding = {"minimal": {"op": "diff"}, "sympy": ["ok"], "sympy_bela": ["ok"]}
    assert _referee_hook.attach("on", [finding], [], referee=given) is not None
    assert finding["referee"] == {"verdict": "equivalent"}
    assert FakeReferee.made == [given] and not given.closed
    _referee_hook.attach("on", [], [])
    assert len(FakeReferee.made) == 2 and FakeReferee.made[1].closed


def test_continuous_batches_share_one_pool_and_referee(monkeypatch):
    from types import SimpleNamespace

    from just.referee import _referee_hook

    seen, batches = [], []

    def run_batch(argv, *, worker_pool=None, worker_jobs=None, referee_worker=None):
        seen.append((worker_pool, referee_worker))
        batches.append((argv, worker_jobs))
        if len(seen) == 3:
            fuzz.INTERRUPTED.set()
        return 0

    FakeReferee.made = []
    monkeypatch.setattr(_referee_hook, "Referee", FakeReferee)
    monkeypatch.setattr(fuzz, "main", run_batch)
    monkeypatch.setattr(fuzz.slots, "allot", lambda jobs, label: nullcontext(jobs))
    monkeypatch.setattr(fuzz.slots, "take_unit", Units(1).take_unit)
    fuzz.INTERRUPTED.clear()
    args = SimpleNamespace(seeds=[4], jobs=1, continuous_pause=0)
    try:
        assert fuzz._continuous(args, ["--continuous", "--seed", "4"]) == 0
    finally:
        fuzz.INTERRUPTED.clear()
    assert len({id(pool) for pool, _ in seen}) == 1
    assert isinstance(seen[0][0], fuzz.WorkerPool)
    first = batches[0][0]
    assert first[first.index("--seed") + 1] == "4"
    assert all("--out" in argv and jobs == 1 for argv, jobs in batches)
    assert [ref for _, ref in seen] == FakeReferee.made * 3
    assert FakeReferee.made[0].closed
    with pytest.raises(RuntimeError, match="closed"):
        seen[0][0].run(["a"], run_case, timeout=1)


def test_continuous_closes_its_pool_when_a_batch_fails(monkeypatch, fake):
    from types import SimpleNamespace

    pools = []

    def run_batch(argv, *, worker_pool=None, worker_jobs=None, referee_worker=None):
        pools.append(worker_pool)
        worker_pool.run(["a"], run_case, timeout=1)
        raise RuntimeError("batch failed")

    monkeypatch.setattr(fuzz, "main", run_batch)
    monkeypatch.setattr(fuzz.slots, "allot", lambda jobs, label: nullcontext(jobs))
    args = SimpleNamespace(seeds=[4], jobs=1, continuous_pause=0)
    with pytest.raises(RuntimeError, match="batch failed"):
        fuzz._continuous(args, ["--continuous"])
    assert FakeDriver.made and all(d.closed for d in FakeDriver.made)
    assert fake.taken == fake.released == 1


def test_continuous_abort_kills_running_workers(monkeypatch, fake):
    from types import SimpleNamespace

    def run_batch(argv, *, worker_pool=None, worker_jobs=None, referee_worker=None):
        worker_pool.run(["a"], run_case, timeout=1)
        raise KeyboardInterrupt  # the second Ctrl-C, out of a batch's phase

    monkeypatch.setattr(fuzz, "main", run_batch)
    monkeypatch.setattr(fuzz.slots, "allot", lambda jobs, label: nullcontext(jobs))
    fuzz.INTERRUPTED.clear()
    args = SimpleNamespace(seeds=[4], jobs=1, continuous_pause=0)
    try:
        assert fuzz._continuous(args, ["--continuous"]) == 0
        assert fuzz.INTERRUPTED.is_set()
    finally:
        fuzz.INTERRUPTED.clear()
    assert FakeDriver.made and all(d.killed and d.closed for d in FakeDriver.made)
    assert fake.taken == fake.released == 1
