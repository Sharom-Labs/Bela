"""Indexed dispatch must preserve upstream xdist's scheduling decisions."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
import random
from types import SimpleNamespace

import pytest
from xdist.scheduler import LoadFileScheduling

ROOT = Path(__file__).resolve().parents[4]
spec = importlib.util.spec_from_file_location(
    "indexed_scheduler", ROOT / "just/testing/pytest_scheduler.py"
)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class Node:
    def __init__(self, name):
        self.gateway = SimpleNamespace(id=name)
        self.shutting_down = False
        self.sent = []

    def send_runtest_some(self, indexes):
        self.sent.append(indexes)

    def shutdown(self):
        self.shutting_down = True


def make_scheduler(cls, collection, count=3, reorder=True):
    config = SimpleNamespace(
        getvalue=lambda name: ["popen"] * count,
        option=SimpleNamespace(loadscopereorder=reorder),
        hook=SimpleNamespace(pytest_collectreport=lambda **kw: None),
    )
    sched = cls(config)
    nodes = [Node(str(i)) for i in range(count)]
    for node in nodes:
        sched.add_node(node)
        sched.add_node_collection(node, collection)
    sched.schedule()
    return sched, nodes


def state(sched, nodes):
    if hasattr(sched, "remaining_scopes"):
        expected = len(sched.workqueue) + sum(
            any(not done for done in unit.values())
            for scopes in sched.assigned_work.values()
            for unit in scopes.values()
        )
        assert sched.remaining_scopes == expected
    return (
        list(sched.workqueue.items()),
        [sched.assigned_work.get(n) for n in nodes],
        [(n.sent, n.shutting_down) for n in nodes],
        sched.has_pending,
        sched.tests_finished,
    )


@pytest.mark.parametrize("seed", range(8))
@pytest.mark.parametrize("reorder", [False, True])
def test_dispatch_and_completion_match_upstream(seed, reorder):
    rng = random.Random(seed)
    collection = [
        f"test_{f}.py::test_{t}[{i}]"
        for f in range(rng.randrange(3, 12))
        for t in range(2)
        for i in range(rng.randrange(1, 7))
    ]
    original, a = make_scheduler(LoadFileScheduling, collection, reorder=reorder)
    indexed, b = make_scheduler(
        module.IndexedLoadFileScheduling, collection, reorder=reorder
    )
    seen = [0] * len(a)
    completed = []
    while original.has_pending:
        assert state(original, a) == state(indexed, b)
        progressed = False
        for i in rng.sample(range(len(a)), len(a)):
            pending = [x for batch in a[i].sent for x in batch]
            if seen[i] < len(pending):
                index = pending[seen[i]]
                seen[i] += 1
                completed.append(index)
                original.mark_test_complete(a[i], index)
                indexed.mark_test_complete(b[i], index)
                progressed = True
        assert progressed
    assert sorted(completed) == list(range(len(collection)))
    assert state(original, a) == state(indexed, b)


def drop_crashed(sched, node):
    """Upstream with the crashed test marked done (what the indexed
    scheduler does: a test that hung must not run again)."""
    for unit in sched.assigned_work[node].values():
        for nodeid, done in unit.items():
            if not done:
                unit[nodeid] = True
                return


def test_crash_requeue_and_replacement_collection_match_upstream():
    collection = [f"test_{f}.py::test_{i}" for f in range(6) for i in range(4)]
    original, a = make_scheduler(LoadFileScheduling, collection)
    indexed, b = make_scheduler(module.IndexedLoadFileScheduling, collection)
    first = a[0].sent[0][0]
    original.mark_test_complete(a[0], first)
    indexed.mark_test_complete(b[0], first)
    crashed = collection[a[0].sent[0][1]]
    drop_crashed(original, a[0])
    assert indexed.remove_node(b[0]) == crashed
    original.remove_node(a[0])
    assert b[0] not in indexed._collection_indexes
    assert state(original, a) == state(indexed, b)
    for sched, nodes in [(original, a), (indexed, b)]:
        new = Node("replacement")
        sched.add_node(new)
        sched.add_node_collection(new, collection)
        nodes.append(new)
        sched.schedule()
    assert state(original, a) == state(indexed, b)


@pytest.mark.parametrize("done_before", [0, 3])
def test_crashed_test_is_reported_once_and_not_run_again(done_before):
    collection = [f"test_{f}.py::test_{i}" for f in range(2) for i in range(4)]
    sched, nodes = make_scheduler(module.IndexedLoadFileScheduling, collection, count=2)
    sent = nodes[0].sent[0]
    for index in sent[:done_before]:
        sched.mark_test_complete(nodes[0], index)
    crashed = collection[sent[done_before]]
    assert sched.remove_node(nodes[0]) == crashed
    replacement = Node("replacement")
    sched.add_node(replacement)
    sched.add_node_collection(replacement, collection)
    sched.schedule()
    resent = [collection[i] for batch in replacement.sent for i in batch]
    assert resent == [collection[i] for i in sent[done_before + 1 :]]
    for index in [i for batch in replacement.sent for i in batch]:
        sched.mark_test_complete(replacement, index)
    for index in [i for batch in nodes[1].sent for i in batch]:
        sched.mark_test_complete(nodes[1], index)
    assert not sched.has_pending
    assert sched.tests_finished
    assert sched.remaining_scopes == 0


def test_replacement_waits_for_its_collection_during_reschedule_and_requeue():
    collection = [f"test_{f}.py::test_{i}" for f in range(8) for i in range(4)]
    sched, nodes = make_scheduler(module.IndexedLoadFileScheduling, collection, count=2)
    sched.remove_node(nodes[0])
    waiting = Node("slow replacement")
    sched.add_node(waiting)
    # Another worker dies while the replacement is still collecting.
    sched.remove_node(nodes[1])
    assert not waiting.sent and not waiting.shutting_down
    ready = Node("fast replacement")
    sched.add_node(ready)
    sched.add_node_collection(ready, collection)
    sched.schedule()
    assert ready.sent and not waiting.sent and not waiting.shutting_down
    sched.add_node_collection(waiting, collection)
    sched.schedule()
    assert waiting.sent


def test_dead_worker_collection_does_not_count_toward_initial_dispatch():
    cls = module.IndexedLoadFileScheduling
    sched = cls(
        SimpleNamespace(
            getvalue=lambda name: ["popen"] * 2,
            option=SimpleNamespace(loadscopereorder=False),
        )
    )
    collection = ["a.py::test_a", "b.py::test_b"]
    dead, steady, replacement = [Node(name) for name in ("dead", "steady", "new")]
    sched.add_node(dead)
    sched.add_node(steady)
    sched.add_node_collection(dead, collection)
    assert sched.remove_node(dead) is None
    sched.add_node(replacement)
    sched.add_node_collection(steady, collection)
    assert not sched.collection_is_completed
    assert not steady.sent and not replacement.sent
    sched.add_node_collection(replacement, collection)
    assert sched.collection_is_completed
    sched.schedule()
    assert steady.sent == [[0]] and replacement.sent == [[1]]


def test_duplicate_ids_retain_first_index_and_completed_filter():
    for cls in [LoadFileScheduling, module.IndexedLoadFileScheduling]:
        sched, nodes = make_scheduler(
            cls, ["a.py::test_x", "a.py::test_x", "b.py::test_y"], count=1
        )
        assert nodes[0].sent == [[0], [2]]
        # Exercise replacement of a node's collection rather than reuse stale indexes.
        sched.registered_collections[nodes[0]] = ["b.py::test_y", "a.py::test_x"]
        sched.workqueue["a.py"] = {"a.py::test_x": False, "already-complete": True}
        sched._assign_work_unit(nodes[0])
        assert nodes[0].sent[-1] == [1]


def test_collection_mismatch_still_reports_and_does_not_dispatch():
    reports = []
    config = SimpleNamespace(
        getvalue=lambda name: ["popen"] * 2,
        option=SimpleNamespace(loadscopereorder=True),
        hook=SimpleNamespace(pytest_collectreport=lambda **kw: reports.append(kw)),
    )
    sched = module.IndexedLoadFileScheduling(config)
    nodes = [Node("a"), Node("b")]
    for node, collection in zip(nodes, [["a.py::test_a"], ["b.py::test_b"]]):
        sched.add_node(node)
        sched.add_node_collection(node, collection)
    sched.schedule()
    assert len(reports) == 1
    assert not any(node.sent for node in nodes)


def test_completion_and_ready_demand_do_not_rescan_a_large_test_dictionary():
    collection = [f"large.py::test_case[{i}]" for i in range(1000)]
    sched, nodes = make_scheduler(module.IndexedLoadFileScheduling, collection, count=1)
    node = nodes[0]

    class CountValues(dict):
        scans = 0

        def values(self):
            self.scans += 1
            assert self.scans == 1, "completed flags were scanned again"
            return super().values()

    unit = CountValues(sched.assigned_work[node]["large.py"])
    sched.assigned_work[node]["large.py"] = unit
    assert sched._pending_of(sched.assigned_work[node]) == 1000
    for i in range(1000):
        sched.mark_test_complete(node, i)
        assert sched._pending_of(sched.assigned_work[node]) == 999 - i
        assert sched.remaining_scopes == (1 if i < 999 else 0)
    assert unit.scans == 1
    assert sched.tests_finished


def test_observed_costs_prioritize_files_without_reordering_tests():
    from collections import OrderedDict

    from just.testing.pytest_file_costs import prioritize

    queue = OrderedDict(
        [
            ("many.py", {"many.py::a": False, "many.py::b": False}),
            ("slow.py", {"slow.py::a": False}),
        ]
    )
    assert list(prioritize(queue, {})) == list(queue)
    history = {"many.py": {"2": 0.1}, "slow.py": {"1": 10.0}}
    ranked = prioritize(queue, history)
    assert list(ranked) == ["slow.py", "many.py"]
    assert ranked["many.py"] is queue["many.py"]
    assert list(ranked["many.py"]) == ["many.py::a", "many.py::b"]
    # A targeted run's count cannot masquerade as a full-file measurement.
    assert list(prioritize(queue, {"slow.py": {"2": 10.0}})) == list(queue)


def test_record_file_costs_merges_partial_and_full_counts():
    from just.testing.pytest_file_costs import KEY, FileCosts

    data = {"a.py": {"10": 5.0}}

    class Cache:
        def get(self, key, default):
            return data

        def set(self, key, value):
            assert key == KEY and value is data

    config = SimpleNamespace(cache=Cache())
    recorder = FileCosts(config)
    for when, duration in [("setup", 0.1), ("call", 0.2), ("teardown", 0.3)]:
        recorder.pytest_runtest_logreport(
            SimpleNamespace(nodeid="a.py::test_x", when=when, duration=duration)
        )
    recorder.pytest_sessionfinish(None, 0)
    assert data["a.py"]["10"] == 5.0
    assert data["a.py"]["1"] == pytest.approx(0.6)


def test_independent_batches_distribute_without_splitting_normal_tests():
    normal = ["a.py::test_a[0]", "a.py::test_a[1]"]
    independent = [f"a.py::test_batch[bela-independent-{i}]" for i in range(6)]
    collection = normal + independent
    sched, nodes = make_scheduler(module.IndexedLoadFileScheduling, collection)
    assert nodes[0].sent[0] == [0, 1]
    assert all(any(i >= 2 for batch in node.sent for i in batch) for node in nodes[1:])
    completed = []
    cursors = [0] * len(nodes)
    while sched.has_pending:
        for i, node in enumerate(nodes):
            pending = [index for batch in node.sent for index in batch]
            if cursors[i] < len(pending):
                index = pending[cursors[i]]
                cursors[i] += 1
                sched.mark_test_complete(node, index)
                completed.append(index)
    assert sorted(completed) == list(range(len(collection)))
