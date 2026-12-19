"""Observed file costs for warm-run scheduling, never test-result caching."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import math
from collections import defaultdict

KEY = "bela/file-costs-v1"


class FileCosts:
    def __init__(self, config):
        self.config = config
        self.seconds = defaultdict(float)
        self.counts = defaultdict(int)
        config._bela_file_costs = config.cache.get(KEY, {})

    def pytest_runtest_logreport(self, report):
        file = report.nodeid.split("::", 1)[0]
        if math.isfinite(report.duration) and report.duration >= 0:
            self.seconds[file] += report.duration
        if report.when == "teardown":
            self.counts[file] += 1

    def pytest_sessionfinish(self, session, exitstatus):
        history = self.config._bela_file_costs
        for file, count in self.counts.items():
            # Retain full-run measurements when a targeted run selects fewer
            # cases. A cost is used only with the matching collection size.
            history.setdefault(file, {})[str(count)] = self.seconds[file]
        self.config.cache.set(KEY, history)


def prioritize(queue, history):
    """Longest observed files first; retain file and in-file test integrity."""
    costs = {}
    for file, unit in queue.items():
        value = history.get(file, {}).get(str(len(unit)))
        if isinstance(value, (int, float)) and math.isfinite(value) and value > 0:
            costs[file] = value
    if not costs:
        return queue
    per_case = sum(costs.values()) / sum(len(queue[file]) for file in costs)
    return type(queue)(
        sorted(
            queue.items(), key=lambda item: -costs.get(item[0], len(item[1]) * per_case)
        )
    )
