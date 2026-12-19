"""Priority shares, reserved CPU slots, and status reporting."""

import pytest
import slots


def test_status_reports_untracked_load(tmp_path, monkeypatch, capsys):
    monkeypatch.setattr(slots, "DIR", tmp_path)
    monkeypatch.setattr(slots, "TOTAL", 1)
    monkeypatch.setattr(slots, "load", lambda: 8)
    held = slots._take(tmp_path, ["slot99.lock"], 1)
    try:
        slots.status()
    finally:
        for lock in held:
            slots._unlock(lock)
    output = capsys.readouterr().out
    assert "1/1 held" in output
    assert "untracked 7.0" in output


@pytest.mark.parametrize(
    ("total", "active", "want", "priority_want", "expected"),
    [
        (6, 7, 6, None, 1),
        (6, 2, 6, None, 3),
        (6, 7, 6, 6, 1),
        (6, 2, 6, 6, 1),
        (6, 2, 6, 1, 5),
        (6, 1, 6, 6, 1),
    ],
)
def test_priority_shares(tmp_path, total, active, want, priority_want, expected):
    clients = slots._take(tmp_path, slots._client_names(), active)
    priority = []
    try:
        if priority_want is not None:
            priority = slots._take(tmp_path, ["prio0.lock"], 1)
            slots._write_info(priority, "gate", priority_want)
            assert slots._share(tmp_path, total, priority_want, True) == min(
                priority_want, max((total + 1) // 2, total - active + 1)
            )
        assert slots._share(tmp_path, total, want, False) == expected
    finally:
        slots.Held([], clients + priority).release()


def test_priority_registration_lifetime(tmp_path, monkeypatch):
    monkeypatch.setenv("BELA_SLOTS_PRIORITY", "1")
    held = slots.acquire(3, directory=tmp_path, total=6, backstop=False)
    try:
        assert len(held) == 3
        assert slots._priorities(tmp_path) == ["prio0.lock"]
        assert slots._info(tmp_path, "prio0.lock")["slots"] == 3
    finally:
        held.release()
    assert slots._priorities(tmp_path) == []
    assert slots._locked(tmp_path, slots._client_names()) == []


def test_priority_elastic_shrinks_and_does_not_regrow(tmp_path, monkeypatch):
    monkeypatch.setattr(slots, "_memory_low", lambda: False)
    monkeypatch.delenv("BELA_SLOTS_PRIORITY", raising=False)
    local = tmp_path / "local"
    local.mkdir()
    held = slots.acquire(6, directory=tmp_path, total=6, backstop=False)
    gate = slots._take(tmp_path, ["client1.lock", "prio1.lock"], 2)
    slots._write_info(gate[1:], "gate", 6)
    try:
        elastic = slots._Elastic(held, 6, local, "lane", tmp_path, 6)
        elastic.resize()  # even when no command holds the ticket
        assert len(held) == 1
        assert slots._capacity(local, 6) == 1
        elastic.resize()
        assert len(held) == 1
        slots.Held([], gate).release()
        gate = []
        elastic.resize()
        assert len(held) == 6  # ordinary opportunistic growth is preserved
    finally:
        held.release()
        slots.Held([], gate).release()


def test_priority_waits_for_full_share(tmp_path, monkeypatch):
    import threading

    monkeypatch.setenv("BELA_SLOTS_PRIORITY", "1")
    monkeypatch.setattr(slots, "PATIENCE", 0)
    monkeypatch.setattr(slots, "PRIORITY_PATIENCE", 2)
    occupied = slots.Held(slots._take(tmp_path, slots._slot_names(6), 4))
    timer = threading.Timer(0.15, occupied.release)
    timer.start()
    try:
        held = slots.acquire(6, directory=tmp_path, total=6, backstop=False)
        try:
            assert len(held) == 6  # ordinary patience=0 would have returned 2
        finally:
            held.release()
    finally:
        timer.join()
        occupied.release()


def test_priority_patience_is_bounded(tmp_path, monkeypatch):
    monkeypatch.setenv("BELA_SLOTS_PRIORITY", "1")
    monkeypatch.setattr(slots, "PRIORITY_PATIENCE", 0)
    occupied = slots.Held(slots._take(tmp_path, slots._slot_names(6), 4))
    try:
        held = slots.acquire(6, directory=tmp_path, total=6, backstop=False)
        try:
            assert len(held) == 2
        finally:
            held.release()
    finally:
        occupied.release()


def test_priority_elastic_keeps_half_under_contention(tmp_path, monkeypatch):
    monkeypatch.setenv("BELA_SLOTS_PRIORITY", "1")
    local = tmp_path / "local"
    local.mkdir()
    held = slots.acquire(6, directory=tmp_path, total=6, backstop=False)
    others = slots._take(tmp_path, slots._client_names(), 6)
    ticket = slots._take(tmp_path, ["ticket.lock"], 1)
    try:
        elastic = slots._Elastic(held, 6, local, "gate", tmp_path, 6)
        elastic.resize()
        assert len(held) == 3
        assert slots._capacity(local, 6) == 3
    finally:
        slots.Held([], others + ticket).release()
        held.release()


def test_interrupted_priority_releases_registration(tmp_path, monkeypatch):
    monkeypatch.setenv("BELA_SLOTS_PRIORITY", "1")

    def interrupt(*args, **kwargs):
        raise KeyboardInterrupt

    monkeypatch.setattr(slots, "_await_memory", interrupt)
    with pytest.raises(KeyboardInterrupt):
        slots.acquire(6, directory=tmp_path, total=6)
    assert slots._priorities(tmp_path) == []
    assert slots._locked(tmp_path, slots._client_names()) == []


def test_waiting_at_backstop_does_not_register_as_cpu_contender(tmp_path, monkeypatch):
    monkeypatch.delenv("BELA_SLOTS_PRIORITY", raising=False)
    monkeypatch.setattr(slots, "_building", 0)

    class CIStarted(Exception):
        pass

    def stopped(label, *, check):
        assert not slots._locked(tmp_path, slots._client_names())
        check()

    def cancel():
        raise CIStarted

    monkeypatch.setattr(slots, "_await_memory", stopped)
    with pytest.raises(CIStarted):
        slots.acquire(2, directory=tmp_path, total=6, check=cancel)
    assert not slots._locked(tmp_path, slots._client_names())


def test_cancel_releases_partial_slots_and_queue_registration(tmp_path, monkeypatch):
    monkeypatch.setenv("BELA_SLOTS_PRIORITY", "1")
    held = slots.Held(slots._take(tmp_path, ["slot1.lock"], 1))

    class CIStarted(Exception):
        pass

    def cancel():
        if slots._locked(tmp_path, ["slot0.lock"]):
            raise CIStarted

    try:
        with pytest.raises(CIStarted):
            slots.acquire(2, directory=tmp_path, total=2, backstop=False, check=cancel)
        assert not slots._locked(
            tmp_path, [*slots._client_names(), "slot0.lock", "ticket.lock"]
        )
        assert not slots._priorities(tmp_path)
        assert slots._locked(tmp_path, ["slot1.lock"])
    finally:
        held.release()


def test_cancel_while_waiting_for_ticket_does_not_release_its_holder(
    tmp_path, monkeypatch
):
    monkeypatch.delenv("BELA_SLOTS_PRIORITY", raising=False)
    monkeypatch.setattr(slots, "_building", 0)
    ticket = slots.Held(slots._take(tmp_path, ["ticket.lock"], 1))

    class CIStarted(Exception):
        pass

    def cancel():
        if slots._locked(tmp_path, slots._client_names()):
            raise CIStarted

    try:
        with pytest.raises(CIStarted):
            slots.acquire(2, directory=tmp_path, total=2, backstop=False, check=cancel)
        assert slots._locked(tmp_path, ["ticket.lock"])
        assert not slots._locked(tmp_path, slots._client_names())
    finally:
        ticket.release()


def test_job_cap_does_not_reduce_the_shared_pool(tmp_path, monkeypatch):
    monkeypatch.setattr(slots, "DIR", tmp_path)
    monkeypatch.setattr(slots, "TOTAL", 6)
    monkeypatch.setattr(slots, "MAX_GRANT", 3)
    monkeypatch.setattr(slots, "_memory_low", lambda: False)
    monkeypatch.setenv("BELA_SLOTS_PRIORITY", "1")
    monkeypatch.delenv("BELA_SLOTS", raising=False)
    with slots.allot(None, elastic=True) as grant:
        assert grant == 3
        other = slots.acquire(3, directory=tmp_path, total=6, backstop=False)
        try:
            assert len(other) == 3
        finally:
            other.release()


def test_gate_gets_three_workers_while_lane_is_full_and_queued(tmp_path, monkeypatch):
    """A gate starts at its fixed worker count without restarting lane jobs."""
    from concurrent.futures import ThreadPoolExecutor
    from threading import Event
    from time import monotonic

    monkeypatch.setattr(slots, "MACHINE_DIR", tmp_path, raising=False)
    monkeypatch.setattr(slots, "GATE_RESERVE", None, raising=False)
    monkeypatch.setattr(slots, "_building", 0)
    monkeypatch.setattr(slots, "_memory_low", lambda: False)
    monkeypatch.delenv("BELA_SLOTS_PRIORITY", raising=False)
    running = slots.acquire(3, directory=tmp_path, total=6, backstop=False)
    queued, stop = Event(), Event()
    original_describe = slots._describe

    def describe(*args):
        queued.set()  # reached the wait after trying to acquire CPU locks
        return original_describe(*args)

    def cancel():
        if stop.is_set():
            raise InterruptedError

    monkeypatch.setattr(slots, "_describe", describe)
    assert len(running) == 3
    with ThreadPoolExecutor(max_workers=1) as executor:
        waiting = executor.submit(
            slots.acquire, 3, directory=tmp_path, total=6, check=cancel
        )
        try:
            assert queued.wait(3), "lane took the gate's share instead of queuing"
            monkeypatch.setenv("BELA_SLOTS_PRIORITY", "1")
            deadline = monotonic() + 3

            def gate_deadline():
                assert monotonic() < deadline, "gate queued behind a lane"

            gate = slots.acquire(
                3,
                directory=tmp_path,
                total=6,
                backstop=False,
                patience=0,
                check=gate_deadline,
            )
            try:
                assert len(gate) == 3 and not waiting.done()
            finally:
                gate.release()
        finally:
            stop.set()
            running.release()
            try:
                waiting.result(timeout=5).release()
            except InterruptedError:
                pass


def test_implicit_build_priority_cannot_borrow_gate_capacity(tmp_path, monkeypatch):
    monkeypatch.setattr(slots, "MACHINE_DIR", tmp_path, raising=False)
    monkeypatch.setattr(slots, "GATE_RESERVE", None, raising=False)
    monkeypatch.delenv("BELA_SLOTS_PRIORITY", raising=False)
    monkeypatch.setenv("BELA_SLOTS_BUILD_PRIORITY", "1")
    monkeypatch.setattr(slots, "_building", 1)
    build = slots.acquire(6, directory=tmp_path, total=6, backstop=False)
    try:
        assert len(build) == 3
    finally:
        build.release()


def test_gate_cpu_ticket_wait_reports_the_holder_every_30_seconds(
    tmp_path, monkeypatch, capsys
):
    import os
    from types import SimpleNamespace

    monkeypatch.setenv("BELA_SLOTS_PRIORITY", "1")
    clock = [0]
    ticket = slots.Held(slots._take(tmp_path, ["gate-ticket.lock"], 1))
    slots._write_info(ticket.slots, "other gate CPU grant", 1)

    def sleep(_):
        clock[0] += 10
        if clock[0] == 70:
            ticket.release()

    try:
        monkeypatch.setattr(
            slots,
            "time",
            SimpleNamespace(
                monotonic=lambda: clock[0], time=slots.time.time, sleep=sleep
            ),
        )
        slots.acquire(1, directory=tmp_path, total=2, backstop=False).release()
    finally:
        ticket.release()
    log = capsys.readouterr().err.splitlines()
    assert len(log) == 3
    for line, seconds in zip(log, (0, 30, 60), strict=True):
        assert (
            f"the gate CPU ticket (held by pid {os.getpid()}: other gate CPU grant)"
            in line
        )
        assert f"({seconds}s so far)" in line


def test_gate_can_request_cpus_with_a_full_lane_queue(tmp_path, monkeypatch):
    monkeypatch.setattr(slots, "CLIENTS", 2)
    monkeypatch.setenv("BELA_SLOTS_PRIORITY", "1")
    lane = slots.Held(slots._take(tmp_path, ["client0.lock", "client1.lock"], 2))
    try:
        grant = slots.acquire(1, directory=tmp_path, total=2, backstop=False)
        try:
            assert len(grant) == 1
        finally:
            grant.release()
    finally:
        lane.release()
