"""Execute items: the screening pass and the paired timing pass.

Screening runs every item once per engine (order alternating by item), with
per-cell wall time and retired instructions, and compares outputs. When an
item looks wrong (different, or one engine failed), SymPy runs a second time
so a nondeterministic cell is not reported as a difference.

The paired pass is for heavy items only: ABBA/BAAB order, two runs per
engine, low-IPC reruns, in a quiet window.
"""

from __future__ import annotations

import json
import os
import shutil
import sys
import time
from pathlib import Path

from just.benchmarks.speed_counters import window_memory
from just.realworld import _compare, _sandbox

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COUNTERS = ROOT / "just/benchmarks/speed_counters.py"
IPC_FLOOR = 0.85
IPC_MIN_INSTRUCTIONS = 50_000_000
RECHECK = {"different", "bela-error", "sympy-error"}


def jsonl_append(path: Path, record: dict):
    with path.open("a", encoding="utf-8") as stream:
        stream.write(json.dumps(record, sort_keys=True) + "\n")


def load_average():
    try:
        return list(os.getloadavg())
    except (AttributeError, OSError):
        return None


def gate_busy() -> str | None:
    """A merge gate or heavy build that would contaminate timing."""
    import slots
    from just.runtime import _slots_build

    if slots.priority_pending():
        return "merge gate (priority slots or gate lock)"
    holder = _slots_build.holder(_slots_build.DIR)
    if holder is not None:
        return f"build lock held: {holder.get('command', '?')[:80]}"
    return None


def outputs(run: dict) -> dict:
    return {
        "status": run["status"],
        "returncode": run["returncode"],
        "events": [e for e in run["events"] if e.get("event") in ("startup", "cell", "done")],
        "stderr_tail": run["stderr_tail"],
    }


def metrics(run: dict) -> dict:
    """Timing extracted from a run's events (outputs are stored separately)."""
    events = run["events"]
    startup = next((e for e in events if e.get("event") == "startup"), {})
    done = next((e for e in events if e.get("event") == "done"), None)
    cells = _compare.run_cells(run)
    started = [e["index"] for e in events if e.get("event") == "cell-start"]
    finished = {c["index"] for c in cells}
    running = next((i for i in reversed(started) if i not in finished), None)
    keys = ("instructions", "cycles", "wall_ns", "peak_footprint_bytes", "background_qos_ns")
    return {
        "status": run["status"],
        "returncode": run["returncode"],
        "completed": done is not None,
        "process_wall_ns": run["process_wall_ns"],
        "startup": {k: startup.get(k) for k in keys},
        "program": {k: (done or {}).get(k) for k in keys},
        "ipc": (done or {}).get("ipc"),
        "peak_footprint_bytes": max(
            [c.get("peak_footprint_bytes") or 0 for c in cells] + [run["max_footprint_polled"] or 0]
        )
        or None,
        "cell_instructions": [c.get("instructions") for c in cells],
        "cell_wall_ns": [c.get("wall_ns") for c in cells],
        "cell_cas": [c.get("cas") for c in cells],
        "cell_peak_growth_bytes": [c.get("window_peak_growth_bytes") for c in cells],
        # This is memory during execution of the cells, including external
        # work within them. Time attribution cannot isolate allocations.
        **window_memory(cells if done is not None and running is None else []),
        "cas": (done or {}).get("cas"),
        "running_cell": running,
        "load_before": run["load_before"],
        "load_after": run["load_after"],
        "engine_version": startup.get("version"),
        "ground_types": startup.get("ground_types"),
        "bela_source_commit": run.get("bela_source_commit"),
    }


def further(fresh: dict, stored: dict) -> bool:
    """A fresh run that got further than a stored killed one (a longer limit)."""
    if not _compare.process_failure(stored):
        return False
    if not _compare.process_failure(fresh):
        return True
    return len(_compare.run_cells(fresh)) > len(_compare.run_cells(stored))


def ipc_outliers(samples: list) -> bool:
    viable = []
    for sample in samples:
        if not sample["completed"]:
            continue
        cas = sample.get("cas")
        if cas is not None:
            instructions, cycles = cas.get("instructions"), cas.get("cycles")
            ipc = instructions / cycles if instructions and cycles else None
        else:
            instructions, ipc = sample["program"]["instructions"], sample["ipc"]
        if ipc and (instructions or 0) >= IPC_MIN_INSTRUCTIONS:
            viable.append(ipc)
    return len(viable) >= 2 and min(viable) < IPC_FLOOR * max(viable)


class Runner:
    def __init__(self, args, interp, versions, out: Path, refdir: Path, mpl, log):
        self.args, self.interp, self.versions = args, interp, versions
        self.out, self.refdir, self.mpl, self.log = out, refdir, mpl, log
        (out / "bela-outputs").mkdir(parents=True, exist_ok=True)

    # One sandboxed process ------------------------------------------------
    def limits(self, timeout: float) -> dict:
        spec = {"RLIMIT_CPU": int(timeout) + 30, "RLIMIT_FSIZE": 512 << 20, "RLIMIT_CORE": 0}
        if sys.platform.startswith("linux"):
            spec["RLIMIT_AS"] = int(self.args.memory_gb * (1 << 30))
        return spec

    def process(self, item, engine, timeout: float | None = None) -> dict:
        timeout = timeout or self.args.timeout
        with _sandbox.Box(keep=self.args.keep_boxes) as box:
            Path(box, "program.json").write_text(
                json.dumps({"cells": item["cells"], "numpy": item["numpy"],
                            "cas_attribution": getattr(self.args, "cas_attribution", True)}),
                encoding="utf-8"
            )
            for helper in ("_child.py", "_cas.py"):
                shutil.copy2(HERE / helper, Path(box, helper))
            shutil.copy2(COUNTERS, Path(box, "speed_counters.py"))
            if self.mpl:
                shutil.copytree(self.mpl, Path(box, ".mpl"))
            before = load_average()
            got = _sandbox.launch(
                self.interp,
                box,
                ["_child.py", engine, "program.json", json.dumps(self.limits(timeout))],
                timeout=timeout,
                memory_bytes=int(self.args.memory_gb * (1 << 30)),
            )
            after = load_average()
        return {
            "status": got.status,
            "returncode": got.returncode,
            "process_wall_ns": got.wall_ns,
            "max_footprint_polled": got.max_footprint,
            "events": got.events,
            "stderr_tail": got.stderr[-3000:],
            "load_before": before,
            "load_after": after,
            "bela_source_commit": self.versions.get("bela_source_commit"),
        }

    def timed(self, item, engine, *, repeat, attempt, position, contended, purpose,
              timeout: float | None = None, extra: dict | None = None) -> dict:
        timeout = timeout or self.args.timeout
        r = self.process(item, engine, timeout)
        jsonl_append(
            self.out / "runs.jsonl",
            {
                "id": item["id"],
                "source": item["source"],
                "engine": engine,
                "repeat": repeat,
                "attempt": attempt,
                "position": position,
                "purpose": purpose,
                "timeout_s": timeout,
                "contended": contended or gate_busy(),
                **(extra or {}),
                **metrics(r),
            },
        )
        return r

    def wait_for_quiet(self):
        busy = gate_busy()
        if busy is None or self.args.contended_ok:
            return busy
        started = time.monotonic()
        while busy is not None:
            if time.monotonic() - started > self.args.gate_wait:
                raise SystemExit(f"still contended after {self.args.gate_wait}s ({busy}); resume later")
            self.log(f"waiting: {busy}")
            time.sleep(30)
            busy = gate_busy()
        return None

    def equivalence(self, pairs) -> dict:
        if not pairs:
            return {}
        with _sandbox.Box() as box:
            Path(box, "pairs.json").write_text(json.dumps(pairs), encoding="utf-8")
            shutil.copy2(HERE / "_equiv.py", Path(box, "_equiv.py"))
            got = _sandbox.launch(
                self.interp,
                box,
                ["_equiv.py", "pairs.json"],
                timeout=min(600, 10 * len(pairs) + 30),
                memory_bytes=int(self.args.memory_gb * (1 << 30)),
            )
        return {e["key"]: e["verdict"] for e in got.events if e.get("event") == "verdict"}

    # SymPy references: stored once per SymPy version ----------------------
    def stored_reference(self, item) -> dict | None:
        name = item["id"].replace("/", "_").replace(":", "_")
        path = self.refdir / f"{name}.json"
        stored = json.loads(path.read_text()) if path.exists() else None
        if stored is None:
            return None
        if stored.get("code_sha256") == item["code_sha256"]:
            return stored
        if not item.get("reference_prefix_sha256") or stored.get("code_sha256") != item["reference_prefix_sha256"]:
            return None
        # Only trailing quoted blocks were removed. The old run is evidence
        # for the unchanged prefix, not for an edited or reordered program.
        n = len(item["cells"])
        runs = []
        for run in stored["runs"]:
            cells = _compare.run_cells(run)
            if len(cells) < n:
                runs.append(run)  # stopped in an unchanged cell
                continue
            events = [e for e in run["events"] if e["event"] == "startup"]
            events.extend(cells[:n])
            events.append({"event": "done"})  # no timing for the projected prefix
            runs.append({**run, "events": events, "status": "exited", "returncode": 0})
        return {**stored, "code_sha256": item["code_sha256"], "runs": runs}

    def reference(self, item, sympy_runs) -> tuple[dict, dict | None, list]:
        name = item["id"].replace("/", "_").replace(":", "_")
        path = self.refdir / f"{name}.json"
        stored = json.loads(path.read_text()) if path.exists() else None
        fresh = [outputs(r) for r in sympy_runs]
        # Upgrade legacy references during normal reference collection,
        # never by adding a SymPy process to an bela-only screen.
        upgraded = stored is not None and len(fresh) >= len(stored["runs"]) and all(
            len(_compare.run_cells(new)) >= len(_compare.run_cells(old))
            and (not _compare.process_failure(new) or _compare.process_failure(old))
            for new, old in zip(fresh, stored["runs"])
        ) and any(
            "bound" in a and "bound" not in b
            for a, b in zip(_compare.run_cells(fresh[0]), _compare.run_cells(stored["runs"][0]))
        )
        if (
            stored is None
            or stored.get("code_sha256") != item["code_sha256"]
            or len(stored["runs"]) < len(fresh)
            or further(fresh[0], stored["runs"][0])
            or upgraded
        ):
            stored = {
                "id": item["id"],
                "code_sha256": item["code_sha256"],
                "versions": {k: self.versions[k] for k in ("sympy", "ground_types", "python")},
                "runs": fresh,
            }
            path.write_text(json.dumps(stored), encoding="utf-8")
        ref = stored["runs"][0]
        ref2 = stored["runs"][1] if len(stored["runs"]) > 1 else None
        drift = [
            c["index"]
            for a, c in zip(_compare.run_cells(ref), _compare.run_cells(fresh[0]))
            if (views := _compare.paired_views(a, c))[0] != views[1]
        ]
        return ref, ref2, drift

    # Passes ----------------------------------------------------------------
    def screen(self, number, item, started):
        contended = self.wait_for_quiet()
        order = ["sympy", "sympy_bela"] if number % 2 == 0 else ["sympy_bela", "sympy"]
        engines = ["sympy_bela"] if getattr(self.args, "bela_only", False) else order
        runs = {}
        for position, engine in enumerate(e for e in order if e in engines):
            runs[engine] = [
                self.timed(item, engine, repeat=0, attempt=0, position=position,
                           contended=contended, purpose="screen")
            ]
        if "sympy" not in runs:
            # bela only: judge against the stored SymPy reference.
            stored = self.stored_reference(item)
            if stored is None:
                verdict = {"class": "skipped", "reason": "no stored SymPy reference"}
                return self.finish(item, runs, verdict, [], attempts=1, started=started, mode="screen")
            runs["sympy"] = []
            ref, ref2 = stored["runs"][0], (stored["runs"][1:] or [None])[0]
            verdict, _ = self.judge(item, ref, ref2, runs)
            return self.finish(item, runs, verdict, [], attempts=1, started=started, mode="screen")
        ref, ref2, drift = self.reference(item, runs["sympy"])
        verdict, cand = self.judge(item, ref, ref2, runs)
        if (
            ref2 is None
            and verdict["class"] in RECHECK
            and runs["sympy"][0]["status"] == "exited"
        ):
            runs["sympy"].append(
                self.timed(item, "sympy", repeat=1, attempt=0, position=2,
                           contended=contended, purpose="determinism")
            )
            ref, ref2, drift = self.reference(item, runs["sympy"])
            verdict, cand = self.judge(item, ref, ref2, runs)
        return self.finish(item, runs, verdict, drift, attempts=1, started=started, mode="screen")

    def paired(self, number, item, started):
        order = ["sympy", "sympy_bela", "sympy_bela", "sympy"]
        if number % 2:
            order = ["sympy_bela", "sympy", "sympy", "sympy_bela"]
        attempts = 0
        for attempt in range(self.args.ipc_reruns + 1):
            attempts += 1
            contended = self.wait_for_quiet()
            runs = {"sympy": [], "sympy_bela": []}
            for position, engine in enumerate(order):
                runs[engine].append(
                    self.timed(item, engine, repeat=len(runs[engine]), attempt=attempt,
                               position=position, contended=contended, purpose="paired")
                )
                if position == 1:
                    stop = {x["status"] for e in runs.values() for x in e}
                    if stop & {"timeout", "memory"} or _compare.skip_reason(outputs(runs["sympy"][0])):
                        break
            if len(runs["sympy"]) < 2:
                break
            flagged = [e for e in runs if ipc_outliers([metrics(r) for r in runs[e]])]
            if not flagged:
                break
            self.log(f"{item['id']}: low-IPC outlier in {flagged}; rerunning")
        ref, ref2, drift = self.reference(item, runs["sympy"])
        verdict, _ = self.judge(item, ref, ref2, runs)
        return self.finish(item, runs, verdict, drift, attempts=attempts, started=started, mode="paired")

    def judge(self, item, ref, ref2, runs):
        cand = outputs(runs["sympy_bela"][0])
        pairs = _compare.pending_pairs(ref, cand, ref2)[: self.args.max_pairs]
        return _compare.classify(ref, cand, ref2, self.equivalence(pairs)), cand

    def finish(self, item, runs, verdict, drift, *, attempts, started, mode):
        name = item["id"].replace("/", "_").replace(":", "_")
        (self.out / "bela-outputs" / f"{name}.json").write_text(
            json.dumps({"id": item["id"], "runs": [outputs(r) for r in runs["sympy_bela"]]}),
            encoding="utf-8",
        )
        unstable = []
        if len(runs["sympy_bela"]) > 1:
            first, second = outputs(runs["sympy_bela"][0]), outputs(runs["sympy_bela"][1])
            unstable = [
                c["index"]
                for a, c in zip(_compare.run_cells(first), _compare.run_cells(second))
                if _compare.view(a) != _compare.view(c)
            ]
        record = {
            "id": item["id"],
            "source": item["source"],
            "origin": item["origin"],
            "licenses": item["licenses"],
            "redistributable": item["redistributable"],
            "mode": mode,
            "cells": len(item["cells"]),
            "notes": item["notes"],
            "attempts": attempts,
            "reference_drift_cells": drift,
            "bela_unstable_cells": unstable,
            "elapsed_s": time.monotonic() - started,
            **verdict,
        }
        if isinstance(verdict.get("cell"), int) and verdict["cell"] < len(item["cells"]):
            record["cell_code"] = item["cells"][verdict["cell"]][:2000]
        jsonl_append(self.out / "classes.jsonl", record)
        return record
