# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "sympy_bela"]
# ///
"""Exact discrete replay with per-engine kill-and-restart deadlines."""

import argparse
import importlib.util
import json
import os
import queue
import subprocess
import sys
import threading
from dataclasses import asdict
from pathlib import Path
from time import monotonic

import sympy as S
from cases import Case, adversarial, controls, generate
from cert import Wrong, check, expected_error, wire


def backend(name):
    if name == "sympy":
        return S
    if path := os.getenv("BELA_HUNT_EXTENSION"):
        key = "sympy_bela._sympy_bela"
        spec = importlib.util.spec_from_file_location(key, path)
        module = importlib.util.module_from_spec(spec)
        sys.modules[key] = module
        spec.loader.exec_module(module)
    import sympy_bela.sympy as sympy_bela

    return sympy_bela


def replay(c, m):
    try:
        raw = c.produce(m)
        value = wire(raw)
    except Exception as exc:  # noqa: BLE001 - observed producer error
        name = type(exc).__name__
        return {
            "status": "expected-error" if expected_error(c, name) else "exception",
            "detail": f"{name}: {exc}",
        }
    try:
        proof = check(c, value)
        result = {"status": "pass", "certificate": proof}
    except Wrong as exc:
        result = {"status": "wrong", "detail": str(exc)}
    except (
        TypeError,
        ValueError,
        ArithmeticError,
        AttributeError,
        NotImplementedError,
    ) as exc:
        result = {"status": "unresolved", "detail": f"{type(exc).__name__}: {exc}"}
    return result | {"value": value}


class Worker:
    def __init__(self, name):
        self.q = queue.Queue()
        self.p = subprocess.Popen(
            [sys.executable, str(Path(__file__).resolve()), "--worker", name],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
        )
        threading.Thread(target=self.read, daemon=True).start()
        if self.q.get(timeout=30) != "ready":
            self.close()
            raise RuntimeError("worker startup failed")

    def read(self):
        for line in self.p.stdout:
            self.q.put(line.strip())
        self.q.put(None)

    def close(self):
        if self.p.poll() is None:
            self.p.kill()
        self.p.wait()
        self.p.stdin.close()
        self.p.stdout.close()

    def run(self, c, deadline):
        self.p.stdin.write(json.dumps(asdict(c)) + "\n")
        self.p.stdin.flush()
        answer = self.q.get(timeout=deadline)
        if answer is None:
            raise EOFError("worker exited")
        return json.loads(answer)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--worker", choices=("sympy_bela", "sympy"))
    p.add_argument(
        "--engines", nargs="+", choices=("sympy_bela", "sympy"), default=["sympy_bela", "sympy"]
    )
    p.add_argument("--controls", action="store_true")
    p.add_argument("--adversarial", action="store_true")

    p.add_argument("--replay", type=Path, help="JSONL case or observed rows")
    p.add_argument("--repeats", type=int, default=8)
    p.add_argument("--seed", type=int, default=7720)
    p.add_argument("--budget", type=float, default=2400)
    p.add_argument("--deadline", type=float, default=2)
    a = p.parse_args()
    if S.__version__ != "1.14.0":
        raise RuntimeError("wrong pinned reference")
    if a.worker:
        m = backend(a.worker)
        print("ready", flush=True)
        for line in sys.stdin:
            print(json.dumps(replay(Case(**json.loads(line)), m)), flush=True)
        return
    start = monotonic()
    workers = {}
    try:
        for c in (
            (
                Case(**r.get("case", r))
                for r in map(json.loads, a.replay.read_text().splitlines())
            )
            if a.replay
            else controls()
            if a.controls
            else adversarial()
            if a.adversarial
            else generate(a.seed, a.repeats)
        ):
            if monotonic() - start > a.budget:
                raise TimeoutError("campaign budget")
            row = {"case": asdict(c)}
            for name in a.engines:
                if name not in workers:
                    workers[name] = Worker(name)
                try:
                    row[name] = workers[name].run(c, a.deadline)
                except (EOFError, queue.Empty, BrokenPipeError) as e:
                    workers.pop(name).close()
                    row[name] = {
                        "status": "deadline" if isinstance(e, queue.Empty) else "crash",
                        "detail": type(e).__name__,
                    }
            print(json.dumps(row), flush=True)
    finally:
        for w in workers.values():
            w.close()
    print(json.dumps({"wall_s": monotonic() - start}), file=sys.stderr)


if __name__ == "__main__":
    main()
