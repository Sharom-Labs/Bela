"""Long-run escalation for items that hit the screening limit.

Steps with growing limits (default 300 s, 1,800 s, 7,200 s). Each step runs,
per item, only the engines that have not finished yet and whose last stop was
a timeout at a lower limit (a memory kill or a crash does not improve with
time, so it is final). Within a step, items bela has not finished come
first: those are our slow spots. Same sandbox and memory limit as every other
pass.

From the second step on (`--bela-unfinished-only later`, the default),
only items bela has not finished are rerun: once bela has finished an
item, more SymPy time would only tighten the lower bound on a win already
recorded. `all` applies that from the first step, `never` escalates every
unfinished engine at every step.

`--budget-hours H` starts no process that could end after H hours, so a
pass fits a night window and the rest resumes the next night.

`--seed-from NAME` starts from a screening run: an engine that finished there
keeps that time and its outputs and is not rerun.

Every process is appended to long-state.jsonl the moment it ends, so an
interrupted pass resumes where it stopped (`--resume`). At the end of each
pass long-results.jsonl and classes.jsonl are rewritten from the state: per
item, both engines' final status, time or lower bound, the bela/SymPy
ratio (exact, or a bound when one engine did not finish), and the class from
comparing the furthest outputs of each engine.
"""

from __future__ import annotations

import json
import time
from pathlib import Path

from just.realworld import _compare, _run

STEPS = (300.0, 1800.0, 7200.0)
ENGINES = ("sympy", "sympy_bela")


def name_of(key: str) -> str:
    return key.replace("/", "_").replace(":", "_")


def result(metrics: dict, limit: float) -> dict:
    finished = bool(metrics["completed"])
    wall = metrics["program"]["wall_ns"]
    cas = metrics.get("cas")
    if not finished:
        cells = [c for c in metrics.get("cell_cas", ()) if c is not None]
        cas = {"wall_ns": sum(c["wall_ns"] for c in cells)} if cells else None
    return {
        "cas_s": cas["wall_ns"] / 1e9 if cas is not None else None,
        "cas_instructions": (cas or {}).get("instructions"),
        "bela_source_commit": metrics.get("bela_source_commit"),
        "status": metrics["status"],
        "finished": finished,
        "limit_s": limit,
        "wall_s": wall / 1e9 if finished and wall else None,
        "bound_s": None if finished else limit,
        "instructions": metrics["program"]["instructions"] if finished else None,
        "retry": metrics["status"] == "timeout",
    }


def needs(state: dict, key: str, engine: str, limit: float) -> bool:
    r = state.get(key, {}).get(engine)
    if r is None:
        return True
    return not r["finished"] and r["retry"] and r["limit_s"] < limit


def wanted(state: dict, key: str, engine: str, limit: float, bela_only: bool = False) -> bool:
    """Whether this step runs `engine` on `key`. With `bela_only`, an item
    runs only while bela can still finish it (both engines then run, so
    the ratio stays exact or bounded on both sides)."""
    if bela_only and not needs(state, key, "sympy_bela", limit):
        return False
    return needs(state, key, engine, limit)


def step_order(state: dict, keys: list, limit: float, bela_only: bool = False) -> list:
    """Pending items, bela-unfinished first, otherwise in input order."""
    pending = [k for k in keys if any(wanted(state, k, e, limit, bela_only) for e in ENGINES)]
    return sorted(pending, key=lambda k: 0 if needs(state, k, "sympy_bela", limit) else 1)


BELA_ONLY = ("later", "all", "never")


def bela_only_at(step: int, policy: str) -> bool:
    """`later`: from the second step on; `all`: every step; `never`."""
    return policy == "all" or (policy == "later" and step > 0)


def ratio(s: dict, a: dict) -> tuple[float | None, str]:
    """bela/SymPy time (above 1: bela slower), exact or bounded."""
    sc, ac = s.get("cas_s"), a.get("cas_s")
    if sc and ac:
        if s["finished"] and a["finished"]:
            return ac / sc, "exact"
        if s["finished"] and a["status"] == "timeout":
            return ac / sc, "at least"
        if a["finished"] and s["status"] == "timeout":
            return ac / sc, "at most"
    return None, "unknown"


def load_state(out: Path) -> dict:
    state: dict = {}
    path = out / "long-state.jsonl"
    if path.is_file():
        for line in path.read_text(encoding="utf-8").splitlines():
            if line.strip():
                r = json.loads(line)
                state.setdefault(r["id"], {})[r["engine"]] = r
    return state


class Long:
    def __init__(self, runner: _run.Runner, items: list, steps, seed: Path | None, log,
                 bela_only: str = "later"):
        self.runner, self.items, self.steps, self.seed, self.log = runner, items, steps, seed, log
        self.bela_only = bela_only
        self.out = runner.out
        (self.out / "long-outputs").mkdir(parents=True, exist_ok=True)
        self.state = load_state(self.out)

    def record(self, key: str, engine: str, res: dict, outputs: dict, **extra):
        res = {"id": key, "engine": engine, **res, **extra}
        Path(self.out / "long-outputs" / f"{name_of(key)}.{engine}.json").write_text(
            json.dumps(outputs), encoding="utf-8"
        )
        _run.jsonl_append(self.out / "long-state.jsonl", res)
        self.state.setdefault(key, {})[engine] = res

    def seed_from_screen(self):
        manifest = self.seed / "manifest.jsonl"
        starts = manifest.read_text(encoding="utf-8").splitlines() if manifest.is_file() else []
        commits = {row.get("versions", {}).get("bela_source_commit")
                   for row in map(json.loads, filter(str.strip, starts))
                   if row.get("event") == "manifest"}
        legacy_commit = next(iter(commits)) if len(commits) == 1 else None
        runs = {}
        for line in (self.seed / "runs.jsonl").read_text(encoding="utf-8").splitlines():
            r = json.loads(line) if line.strip() else None
            if r and r.get("purpose", "screen") == "screen" and r["repeat"] == 0:
                commit = r.setdefault("bela_source_commit", legacy_commit)
                if r["engine"] == "sympy_bela" and commit != self.runner.versions.get("bela_source_commit"):
                    continue
                runs.setdefault((r["id"], r["engine"]), r)
        for item in self.items:
            key = item["id"]
            for engine in ENGINES:
                r = runs.get((key, engine))
                if (r is None or not r["completed"] or engine in self.state.get(key, {})
                        or (getattr(self.runner.args, "cas_attribution", True) and r.get("cas") is None)):
                    continue
                if engine == "sympy":
                    ref = self.runner.refdir / f"{name_of(key)}.json"
                    stored = json.loads(ref.read_text()) if ref.is_file() else None
                    outputs = stored["runs"][0] if stored else None
                else:
                    path = self.seed / "bela-outputs" / f"{name_of(key)}.json"
                    outputs = json.loads(path.read_text())["runs"][0] if path.is_file() else None
                if outputs is not None and not _compare.process_failure(outputs):
                    self.record(key, engine, result(r, r["timeout_s"]), outputs, step_s=0,
                                seeded_from=self.seed.name)

    def run(self, budget_s: float | None = None):
        """Escalate; with a budget, start no process that could end after it
        (the rest resumes later with --resume)."""
        started = time.monotonic()
        if self.seed is not None:
            self.seed_from_screen()
        by_id = {i["id"]: i for i in self.items}
        keys = [i["id"] for i in self.items]
        for index, limit in enumerate(self.steps):
            only = bela_only_at(index, self.bela_only)
            order = step_order(self.state, keys, limit, only)
            self.log(f"step {limit:g} s: {len(order)} items" + (" (bela unfinished only)" if only else ""))
            for number, key in enumerate(order):
                item = by_id[key]
                engines = [e for e in ENGINES if wanted(self.state, key, e, limit, only)]
                if number % 2:
                    engines.reverse()
                for position, engine in enumerate(engines):
                    if budget_s is not None and time.monotonic() - started + limit > budget_s:
                        self.log(f"budget reached at step {limit:g} s; resume later with --resume")
                        self.summarize(by_id)
                        return False
                    contended = self.runner.wait_for_quiet()
                    raw = self.runner.timed(item, engine, repeat=0, attempt=0, position=position,
                                            contended=contended, purpose="long", timeout=limit,
                                            extra={"step_s": limit})
                    if engine == "sympy":
                        self.runner.reference(item, [raw])  # keeps the furthest SymPy run
                    self.record(key, engine, result(_run.metrics(raw), limit), _run.outputs(raw),
                                step_s=limit)
                    r = self.state[key][engine]
                    told = f"{r['wall_s']:.1f} s" if r["finished"] else f"{r['status']} at {limit:g} s"
                    self.log(f"  [{number + 1}/{len(order)}] {key[:48]} {engine}: {told}")
        self.summarize(by_id)
        return True

    def summarize(self, by_id: dict):
        results, classes = [], []
        for key, item in by_id.items():
            got = self.state.get(key, {})
            if set(got) != set(ENGINES):
                continue
            s, a = got["sympy"], got["sympy_bela"]
            value, kind = ratio(s, a)
            load = lambda e: json.loads(
                (self.out / "long-outputs" / f"{name_of(key)}.{e}.json").read_text(encoding="utf-8")
            )
            ref, cand = load("sympy"), load("sympy_bela")
            pairs = _compare.pending_pairs(ref, cand, None)[: self.runner.args.max_pairs]
            verdict = _compare.classify(ref, cand, None, self.runner.equivalence(pairs))
            strip = lambda r: {k: r.get(k) for k in ("status", "finished", "limit_s", "wall_s", "bound_s",
                                                     "instructions", "cas_s", "cas_instructions", "bela_source_commit")}
            results.append({
                "id": key,
                "source": item["source"],
                "class": verdict["class"],
                "limit_s": max(s["limit_s"], a["limit_s"]),
                "sympy": strip(s),
                "sympy_bela": strip(a),
                "bela_over_sympy": value,
                "ratio_kind": kind,
            })
            record = {
                "id": key, "source": item["source"], "origin": item["origin"],
                "licenses": item["licenses"], "redistributable": item["redistributable"],
                "mode": "long", "cells": len(item["cells"]), "notes": item["notes"], **verdict,
            }
            if isinstance(verdict.get("cell"), int) and verdict["cell"] < len(item["cells"]):
                record["cell_code"] = item["cells"][verdict["cell"]][:2000]
            classes.append(record)
        write = lambda name, rows: (self.out / name).write_text(
            "".join(json.dumps(r, sort_keys=True) + "\n" for r in rows), encoding="utf-8"
        )
        write("long-results.jsonl", results)
        write("classes.jsonl", classes)
        done = [r["id"] for r in results if r["sympy"]["finished"] and r["sympy_bela"]["finished"]]
        (self.out / "finished-both.txt").write_text("".join(f"{k}\n" for k in done), encoding="utf-8")
        rest = [r["id"] for r in results if r["id"] not in set(done)]
        (self.out / "unfinished.txt").write_text("".join(f"{k}\n" for k in rest), encoding="utf-8")
