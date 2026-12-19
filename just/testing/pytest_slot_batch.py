"""Amortize private-pool locking across short, already queued pytest cases.

A worker never holds more than one unit and releases at queue exhaustion,
32 tests, or 50ms (whichever comes first). Long tests still release at their
end. Explicit child-work handoffs release the same owned unit as before.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import time


class SlotBatch:
    def __init__(self, held, take, clock=time.monotonic):
        self.held, self.take, self.clock = held, take, clock
        self.count = 0
        self.started = 0.0

    def enter(self):
        if not self.held:
            self.held.append(self.take())
            self.started = self.clock()
            self.count = 0

    def finish(self, queued):
        self.count += 1
        if not queued or self.count >= 32 or self.clock() - self.started >= 0.05:
            self.release()

    def release(self):
        while self.held:
            self.held.pop().release()
        self.count = 0
