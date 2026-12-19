"""Offline harness. External runners provide a callback, never a bundled model client."""

import argparse
import hashlib
import json
import math
import time
from collections import defaultdict
from dataclasses import asdict, dataclass
from pathlib import Path

from .adapters import OPERATIONS, SymPy, bela, Unsupported, WolframStub, code
from .corpus import HERE
from .judge import score


class BudgetExceeded(RuntimeError):
    pass


@dataclass(frozen=True)
class Budget:
    calls: int = 8
    tokens_in: int = 16000
    tokens_out: int = 4000
    wall_seconds: float = 20

    def __post_init__(self):
        if any(
            type(n) is not int or n < 0
            for n in (self.calls, self.tokens_in, self.tokens_out)
        ):
            raise ValueError("count budgets must be nonnegative integers")
        if not math.isfinite(self.wall_seconds) or self.wall_seconds <= 0:
            raise ValueError("wall_seconds must be finite and positive")


DEFAULT_BUDGET = Budget()


class Session:
    """Per-task metered interface given to an external runner (not directly to a model)."""

    def __init__(self, backend, budget):
        self._backend = backend
        self.budget = budget
        self.operations = {k: OPERATIONS[k] for k in backend.operations}
        self.calls = 0
        self.backend_requests = 0
        self.tokens_in = self.tokens_out = None
        self.start = time.monotonic()
        self.violation = None

    @property
    def remaining_seconds(self):
        return max(0, self.budget.wall_seconds - (time.monotonic() - self.start))

    def _fail(self, reason):
        self.violation = reason
        raise BudgetExceeded(reason)

    def check(self):
        if self.violation:
            raise BudgetExceeded(self.violation)
        if self.remaining_seconds <= 0:
            self._fail("wall_seconds")

    def charge_tokens(self, tokens_in, tokens_out):
        """Supply actual counts for one model turn, including the full input context."""
        if any(type(n) is not int or n < 0 for n in (tokens_in, tokens_out)):
            raise ValueError("token counts must be nonnegative integers")
        self.tokens_in = (self.tokens_in or 0) + tokens_in
        self.tokens_out = (self.tokens_out or 0) + tokens_out
        if self.tokens_in > self.budget.tokens_in:
            self._fail("tokens_in")
        if self.tokens_out > self.budget.tokens_out:
            self._fail("tokens_out")
        self.check()

    def call(self, op, args):
        self.check()
        if self.calls >= self.budget.calls:
            self._fail("calls")
        self.calls += 1
        before = getattr(self._backend, "requests", None)
        try:
            if op not in self.operations:
                raise Unsupported(str(op))
            return self._backend.call(op, args)
        finally:
            if before is not None:
                self.backend_requests += self._backend.requests - before
            self.check()


def load_split(split, directory=HERE):
    if split not in {"public", "held-out"}:
        raise ValueError("invalid split name")
    directory = Path(directory)
    manifest = json.loads((directory / "splits.json").read_text(encoding="utf-8"))[
        split
    ]
    data = (directory / f"{split}.jsonl").read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    if digest != manifest["sha256"]:
        raise ValueError("split SHA-256 mismatch")
    rows = [json.loads(line) for line in data.splitlines()]
    if (
        len(rows) != manifest["count"]
        or len({row["id"] for row in rows}) != len(rows)
        or not rows
    ):
        raise ValueError("missing or duplicate tasks")
    return rows, digest


def oracle(task):
    criteria = task["acceptance"]
    if criteria["check"] == "code":
        return code(criteria["reference"], task["tool_example"]["args"]["variables"])
    return criteria["reference"]


def wrong(task):
    ref = task["acceptance"]["reference"]
    if task["acceptance"]["check"] == "code":
        return code(
            [["9999"] * len(r) for r in ref], task["tool_example"]["args"]["variables"]
        )
    if isinstance(ref, list):
        return [["9999"] * len(r) if isinstance(r, list) else "9999" for r in ref]
    if isinstance(ref, dict):
        return {"unit": "wrong", "value": "9999"}
    return "9999"


def run(
    backend,
    callback=None,
    *,
    split="public",
    directory=HERE,
    budget=DEFAULT_BUDGET,
    baseline=None,
    runner_label="external",
    model=None,
    settings=None,
):
    """Call callback(prompt, session) per task. A labelled external model must report usage."""
    if (baseline is None) == (callback is None):
        raise ValueError("choose exactly one baseline or callback")
    if baseline not in {None, "oracle", "wrong", "direct"}:
        raise ValueError("unknown baseline")
    rows, digest = load_split(split, directory)
    results = []
    for task in rows:
        session = Session(backend, budget)
        status, answer = "answered", None
        try:
            if baseline == "oracle":
                answer = oracle(task)
            elif baseline == "wrong":
                answer = wrong(task)
            elif baseline == "direct":
                answer = session.call(**task["tool_example"])
            else:
                answer = callback(task["prompt"], session)
        except BudgetExceeded:
            status = "budget_exceeded" if session.violation else "error"
        except Unsupported:
            status = "unsupported"
        except Exception:  # noqa: BLE001 - isolate a failure in an external callback
            status = "error"
        try:
            session.check()
        except BudgetExceeded:
            status = "budget_exceeded" if session.violation else "error"
        elapsed = time.monotonic() - session.start
        if model is not None and session.tokens_in is None and status == "answered":
            status = "unmetered"
        points = score(task, answer) if status == "answered" else 0
        results.append(
            {
                "task_id": task["id"],
                "area": task["area"],
                "difficulty": task["difficulty"],
                "status": status,
                "score": points,
                "calls": session.calls,
                "backend_requests": session.backend_requests
                if hasattr(backend, "requests")
                else None,
                "tokens_in": session.tokens_in,
                "tokens_out": session.tokens_out,
                "wall_seconds": elapsed,
                "budget_violation": session.violation,
            }
        )
    areas = defaultdict(list)
    for row in results:
        areas[row["area"]].append(row["score"])
    return {
        "schema_version": 1,
        "split": split,
        "split_sha256": digest,
        "backend": {"name": backend.name, "version": backend.version},
        "runner": {
            "label": baseline or runner_label,
            "model": model,
            "settings": settings or {},
        },
        "budget": asdict(budget),
        "summary": {
            "score": sum(r["score"] for r in results) / len(results),
            "count": len(results),
            "by_area": {
                area: {"count": len(values), "score": sum(values) / len(values)}
                for area, values in sorted(areas.items())
            },
        },
        "tasks": results,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["oracle", "wrong", "direct", "prompts"])
    parser.add_argument("--split", choices=["public", "held-out"], default="public")
    parser.add_argument("--directory", type=Path, default=HERE)
    parser.add_argument(
        "--backend", choices=["sympy", "sympy_bela", "wolfram-stub"], default="sympy"
    )
    parser.add_argument("--output", type=Path)
    options = parser.parse_args()
    if options.mode == "prompts":
        rows, _ = load_split(options.split, options.directory)
        output = "".join(
            json.dumps({"id": row["id"], "prompt": row["prompt"]}) + "\n"
            for row in rows
        )
    else:
        backend = {"sympy": SymPy, "sympy_bela": bela, "wolfram-stub": WolframStub}[
            options.backend
        ]()
        record = run(
            backend,
            split=options.split,
            directory=options.directory,
            baseline=options.mode,
        )
        output = json.dumps(record, indent=2, allow_nan=False) + "\n"
    if options.output:
        options.output.write_text(output, encoding="utf-8")
    else:
        print(output, end="")


if __name__ == "__main__":
    main()
