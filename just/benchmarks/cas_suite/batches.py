"""Run requests through isolated batch processes with a per-request timeout.

One fresh process per batch. A request that exceeds its elapsed cap, or a
worker that dies, costs only that request: the process tree is killed and a
fresh process takes the rest of the batch. Nothing is shared between batches.
"""

import json
import os
import queue
import subprocess
import threading
import time

import psutil

PREFIX = "CAS_EVENT "


def kill_tree(proc):
    try:
        parent = psutil.Process(proc.pid)
        children = parent.children(recursive=True)
    except psutil.NoSuchProcess:
        children = []
    for p in [*children]:
        try:
            p.kill()
        except psutil.NoSuchProcess:
            pass
    if proc.poll() is None:
        proc.kill()
    proc.wait()


def environment():
    env = dict(
        os.environ,
        PYTHONHASHSEED="0",
        OMP_NUM_THREADS="1",
        OPENBLAS_NUM_THREADS="1",
        MKL_NUM_THREADS="1",
        RAYON_NUM_THREADS="1",
        PYTHONNOUSERSITE="1",
    )
    # SymPy's default pure-Python ground types (what a plain `pip install
    # sympy` gets), even when python-flint happens to be installed.
    env.setdefault("SYMPY_GROUND_TYPES", "python")
    env.pop("PYTHONPATH", None)
    env.pop("PYTHONHOME", None)
    return env


class Worker:
    def __init__(self, command, config, cwd, setup_timeout):
        self.proc = subprocess.Popen(
            command,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            encoding="utf-8",
            errors="replace",
            env=environment(),
            cwd=cwd,
        )
        self.events = queue.Queue()
        self.tail = []
        self.reader = threading.Thread(target=self._read, daemon=True)
        self.reader.start()
        self.proc.stdin.write(json.dumps(config) + "\n")
        self.proc.stdin.flush()
        event = self.wait(setup_timeout)
        if not isinstance(event, dict) or event.get("event") != "ready":
            detail = (event.get("error") if isinstance(event, dict) else event) or ""
            detail = f"{detail} {' '.join(self.tail[-5:])}"
            self.close()
            raise RuntimeError(f"worker failed to start: {detail}"[:2000])
        self.info = {k: v for k, v in event.items() if k != "event"}

    def _read(self):
        for line in self.proc.stdout:
            if line.startswith(PREFIX):
                try:
                    self.events.put(json.loads(line[len(PREFIX) :]))
                    continue
                except ValueError:
                    pass
            self.tail = [*self.tail[-20:], line.rstrip()[-300:]]
        self.events.put(None)

    def wait(self, timeout):
        try:
            return self.events.get(timeout=max(0.001, timeout))
        except queue.Empty:
            return "timeout"

    def close(self):
        kill_tree(self.proc)
        self.reader.join()
        try:
            self.proc.stdin.close()
        except BrokenPipeError:
            pass
        self.proc.stdout.close()


def run_batch(command, config, requests, *, cwd, timeout, setup_timeout=120):
    """Yield (request, record, worker_info) for every request, in order."""
    pending = list(requests)
    while pending:
        try:
            worker = Worker(command, config, cwd, setup_timeout)
        except RuntimeError as exc:
            request = pending.pop(0)
            yield request, {"status": "error", "error": str(exc)}, {}
            continue
        try:
            while pending:
                request = pending[0]
                try:
                    worker.proc.stdin.write(json.dumps(request) + "\n")
                    worker.proc.stdin.flush()
                except OSError as exc:
                    pending.pop(0)
                    yield (
                        request,
                        {"status": "error", "error": f"worker I/O: {exc}"},
                        {},
                    )
                    break
                start = time.perf_counter()
                deadline = start + timeout
                partial = {}
                while True:
                    event = worker.wait(deadline - time.perf_counter())
                    if event == "timeout":
                        record = {
                            **partial,
                            "status": "timeout",
                            "error": f"elapsed timeout {timeout}s",
                        }
                        break
                    if event is None:
                        record = {
                            **partial,
                            "status": "error",
                            "error": "worker died: " + " | ".join(worker.tail[-3:]),
                        }
                        break
                    if event.get("id") != request["id"]:
                        continue
                    if event.get("event") == "partial":
                        partial = {
                            k: v for k, v in event.items() if k not in {"event", "id"}
                        }
                        continue
                    record = {
                        k: v for k, v in event.items() if k not in {"event", "id"}
                    }
                    break
                record["elapsed_seconds"] = time.perf_counter() - start
                pending.pop(0)
                yield request, record, worker.info
                if record["status"] in {"timeout"} or event is None:
                    break  # fresh process for the rest of the batch
        finally:
            worker.close()
