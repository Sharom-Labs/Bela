"""Bounded amortization must never leak a slot or acquire nested ownership."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


from just.testing.pytest_slot_batch import SlotBatch


def setup_batch():
    held, taken, released = [], [], []
    now = [0.0]

    class Token:
        def release(self):
            released.append(self)

    def take():
        token = Token()
        taken.append(token)
        return token

    return SlotBatch(held, take, lambda: now[0]), held, taken, released, now


def test_batch_reuses_one_unit_and_yields_after_32_cases():
    batch, held, taken, released, _now = setup_batch()
    for _ in range(32):
        batch.enter()
        assert len(held) == 1 and len(taken) == 1
        batch.finish(queued=True)
    assert len(released) == 1 and not held
    batch.enter()
    assert len(taken) == 2
    batch.finish(queued=False)
    assert len(released) == 2 and not held


def test_batch_yields_after_time_budget_or_queue_exhaustion():
    batch, held, _taken, released, now = setup_batch()
    batch.enter()
    now[0] = 0.06
    batch.finish(queued=True)
    assert len(released) == 1 and not held
    batch.enter()
    batch.finish(queued=False)
    assert len(released) == 2 and not held


def test_batch_exit_releases_retained_unit():
    batch, held, _taken, released, _now = setup_batch()
    batch.enter()
    batch.finish(queued=True)
    assert held
    batch.release()
    batch.release()
    assert len(released) == 1 and not held
