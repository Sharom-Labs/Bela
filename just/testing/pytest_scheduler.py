"""Indexed xdist file scheduling, with observed warm-run file priorities.

Avoid quadratic list.index dispatch and repeated scans of completed test flags.
Without cost history, scheduling matches upstream. With history, expensive files
start first; in-file order, validation, completion and crash recovery stay intact,
except that the test a worker died in is not run again (see remove_node).
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


from xdist.scheduler import LoadFileScheduling


class IndexedLoadFileScheduling(LoadFileScheduling):
    def __init__(self, config, log=None):
        super().__init__(config, log)
        self._collection_indexes = {}
        self._pending_counts = {}
        self._pending_scopes = set()
        self._prioritized = False

    def _split_scope(self, nodeid):
        # Opt in only for parametrized batches whose work is process-isolated
        # and has no ordering or fixture-state dependency on adjacent items.
        _, bracket, parameter = nodeid.rpartition("[")
        if bracket and parameter.startswith("bela-independent-"):
            return nodeid
        return super()._split_scope(nodeid)

    def _pending_count(self, work_unit):
        key = id(work_unit)
        cached = self._pending_counts.get(key)
        if cached is None or cached[0] is not work_unit:
            cached = [work_unit, sum(not done for done in work_unit.values())]
            self._pending_counts[key] = cached
        return cached[1]

    def _pending_of(self, workload):
        return sum(self._pending_count(unit) for unit in workload.values())

    @property
    def remaining_scopes(self):
        return len(self.workqueue) + len(self._pending_scopes)

    def _reschedule(self, node):
        if node in self.registered_collections:
            super()._reschedule(node)

    def schedule(self):
        replacing = self.collection is not None
        super().schedule()
        if replacing:
            # xdist waits for its next item (or shutdown) before starting
            # the first one. A replacement has no lookahead from the
            # initial dispatch; a singleton scope cannot get it started.
            for node in self.nodes:
                if (
                    node in self.registered_collections
                    and not node.shutting_down
                    and self._pending_of(self.assigned_work[node]) == 1
                ):
                    self._reschedule(node)

    def _assign_work_unit(self, node):
        collection = self.registered_collections[node]
        if not self._prioritized:
            self._prioritized = True
            history = getattr(self.config, "_bela_file_costs", {})
            if self.config.option.loadscopereorder and history:
                from just.testing.pytest_file_costs import prioritize

                self.workqueue = prioritize(self.workqueue, history)
        assert self.workqueue
        scope, work_unit = self.workqueue.popitem(last=False)
        self.assigned_work.setdefault(node, {})[scope] = work_unit
        if self._pending_count(work_unit):
            self._pending_scopes.add(scope)
        else:
            self._pending_scopes.discard(scope)
        cached = self._collection_indexes.get(node)
        if cached is None or cached[0] is not collection:
            # Match list.index's first occurrence, including duplicate IDs.
            indexes = {}
            for index, nodeid in enumerate(collection):
                indexes.setdefault(nodeid, index)
            cached = collection, indexes
            self._collection_indexes[node] = cached
        node.send_runtest_some(
            [
                cached[1][nodeid]
                for nodeid, completed in work_unit.items()
                if not completed
            ]
        )

    def mark_test_complete(self, node, item_index, duration=0):
        nodeid = self.registered_collections[node][item_index]
        scope = self._split_scope(nodeid)
        unit = self.assigned_work[node][scope]
        self._pending_count(unit)
        if not unit[nodeid]:
            self._pending_counts[id(unit)][1] -= 1
            if self._pending_counts[id(unit)][1] == 0:
                self._pending_scopes.discard(scope)
        super().mark_test_complete(node, item_index, duration)

    def remove_node(self, node):
        self._collection_indexes.pop(node, None)
        if self.collection is None:
            # Before first dispatch, only live workers count towards the
            # initial collection quorum. Afterwards xdist retains a reference
            # collection for validating replacements, even if all nodes died.
            self.registered_collections.pop(node, None)
        workload = self.assigned_work.get(node, {})
        # The base method requeues unfinished scopes and may immediately
        # assign them to another node. Retire old ownership BEFORE it does so.
        self._pending_scopes.difference_update(workload)
        crashitem = None
        for unit in workload.values():
            crashitem = next((n for n, done in unit.items() if not done), None)
            if crashitem is not None:
                # xdist reports the test the worker died in as failed, then
                # requeues its whole file with that test still pending: a
                # test killed for hanging (just/testing/pytest_hard_timeout.py)
                # would run, and hang, again on every replacement worker
                # until xdist's restart limit ended the whole run.
                self._pending_count(unit)
                unit[crashitem] = True
                self._pending_counts[id(unit)][1] -= 1
                break
        # Requeue only unfinished scopes. Dispatching a completed scope
        # sends an empty batch, so the worker can sit idle with pending work
        # elsewhere in the queue and no completion event to drive scheduling.
        self.assigned_work.pop(node)
        if crashitem is None:
            return None
        self.workqueue.update(
            (scope, unit)
            for scope, unit in workload.items()
            if self._pending_count(unit)
        )
        for other in self.assigned_work:
            self._reschedule(other)
        return crashitem
