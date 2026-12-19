# /// script
# requires-python = ">=3.12"
# ///
"""Measure how often a top-level result cache would hit, before building one.

    just result-cache realworld --sources stackoverflow,stack,marimo --sample 600 --name rw
    just result-cache realworld --sources fricas,reduce,fungrim --sample 300 --name problems
    just result-cache suite --files 80 --name suite        # SymPy's tests on bela
    just result-cache bench --name bench                   # sympy_benchmarks cases
    just result-cache report --name rw --name problems --name suite --name bench

Every public entry point of `sympy_bela.sympy` and `sympy_bela` is wrapped by
_probe.py (no engine change); calls from user code are keyed (arguments,
assumptions, keywords, context, mutable contents) and their retired
instructions counted. Real-world items run in the real-world sandbox
(`just realworld env` builds the environment from the current checkout);
notebooks run twice in one process to model a rerun. Results go to
target/result-cache/NAME/. Items wait while a merge gate runs. Real SymPy is
never run: SymPy's test files are executed on bela through the suite
redirect, as the guard harness does.
"""

from __future__ import annotations

import argparse
import json
import random
import shutil
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]

from just.realworld import _corpus, _env, _sandbox
from just.result_cache import _report

OUT = ROOT / "target/result-cache"
REALWORLD = ROOT / "just/realworld"
COUNTERS = ROOT / "just/benchmarks/speed_counters.py"
NOTEBOOKS = {"stack", "marimo"}
_lock = threading.Lock()


def gate_running() -> bool:
    if sys.platform == "win32":
        return False
    probe = subprocess.run(
        ["pgrep", "-f", "pre_gat[e].py"], check=False, capture_output=True, text=True
    )
    return bool(probe.stdout.strip())


def wait_for_gate():
    while gate_running():
        print("paused: merge gate running", flush=True)
        time.sleep(60)


def done_ids(path: Path) -> set:
    if not path.is_file():
        return set()
    return {
        json.loads(line)["id"] for line in path.open(encoding="utf-8") if line.strip()
    }


def append(path: Path, record: dict):
    with _lock, path.open("a", encoding="utf-8") as stream:
        stream.write(json.dumps(record) + "\n")


def pool(jobs, workers):
    with ThreadPoolExecutor(max_workers=workers) as executor:
        for future in [executor.submit(job) for job in jobs]:
            future.result()


# Real-world items, sandboxed ------------------------------------------------
def realworld_item(interp, item, out: Path, timeout: float, mpl):
    passes = 2 if item["source"] in NOTEBOOKS else 1
    program = {
        "cells": item["cells"],
        "numpy": item["numpy"],
        "cas_attribution": True,
        "probe": True,
        "passes": passes,
    }
    limits = {
        "RLIMIT_CPU": int(timeout * passes) + 30,
        "RLIMIT_FSIZE": 512 << 20,
        "RLIMIT_CORE": 0,
    }
    with _sandbox.Box() as box:
        Path(box, "program.json").write_text(json.dumps(program), encoding="utf-8")
        for helper in ("_child.py", "_cas.py"):
            shutil.copy2(REALWORLD / helper, Path(box, helper))
        shutil.copy2(COUNTERS, Path(box, "speed_counters.py"))
        shutil.copy2(HERE / "_probe.py", Path(box, "_probe.py"))
        if mpl:
            shutil.copytree(mpl, Path(box, ".mpl"))
        got = _sandbox.launch(
            interp,
            box,
            ["_child.py", "sympy_bela", "program.json", json.dumps(limits)],
            timeout=timeout * passes,
            memory_bytes=8 << 30,
        )
    cells = []
    for event in got.events:
        if event.get("event") != "cell":
            continue
        cells.append(
            {
                "index": event["index"],
                "pass": event.get("pass", 0),
                "cas": (event.get("cas") or {}).get("instructions"),
                "error": (event.get("error") or {}).get("type"),
                "probe": event.get("probe"),
            }
        )
    return {
        "id": item["id"],
        "source": item["source"],
        "origin": item.get("origin"),
        "passes": passes,
        "status": got.status,
        "completed": any(e.get("event") == "done" for e in got.events),
        "cells": cells,
        "stderr_tail": got.stderr[-1500:] if not cells else "",
        "retention": [
            {k: e[k] for k in ("pass", "own_nodes", "live_hashes", "truncated")}
            for e in got.events
            if e.get("event") == "retention"
        ],
    }


def cmd_realworld(args):
    from just.realworld import realworld as rw

    python = _env.python()
    meta = _env.require_checkout(python)
    interp = _sandbox.Interpreter.probe(python)
    _sandbox.selftest(interp)
    mpl = rw.matplotlib_cache(interp, ROOT / "target/realworld/cache/mpl-result-cache")
    out = OUT / args.name
    out.mkdir(parents=True, exist_ok=True)
    (out / "meta.json").write_text(
        json.dumps(
            {
                "bela_source_commit": meta.get("source_commit"),
                "kind": "realworld",
                "sources": args.sources,
            }
        )
    )
    items = _corpus.load(args.sources.split(","), sample=args.sample, seed=args.seed)
    done = done_ids(out / "items.jsonl")
    todo = [i for i in items if i["id"] not in done]
    print(f"{len(todo)} items to run ({len(done)} done)", flush=True)
    counter = iter(range(1, len(todo) + 1))

    def job(item):
        def run():
            wait_for_gate()
            record = realworld_item(interp, item, out, args.timeout, mpl)
            append(out / "items.jsonl", record)
            n = next(counter)
            if n % 25 == 0:
                print(f"{n}/{len(todo)}", flush=True)

        return run

    pool([job(i) for i in todo], args.jobs)


# SymPy's own tests on bela -------------------------------------------------
def cmd_suite(args):
    python = _env.python()
    meta = _env.require_checkout(python)
    site = next((python.parent.parent / "lib").glob("python3*/site-packages"))
    base = site / "sympy"
    files = sorted(str(p.relative_to(base)) for p in base.rglob("tests/test_*.py"))
    random.Random(args.seed).shuffle(files)
    files = files[: args.files]
    out = OUT / args.name
    out.mkdir(parents=True, exist_ok=True)
    (out / "meta.json").write_text(
        json.dumps({"bela_source_commit": meta.get("source_commit"), "kind": "suite"})
    )
    done = done_ids(out / "items.jsonl")

    def job(rel):
        def run():
            wait_for_gate()
            partial = out / "partial" / (rel.replace("/", "_") + ".jsonl")
            partial.parent.mkdir(exist_ok=True)
            partial.unlink(missing_ok=True)
            argv = [
                str(python),
                "-B",
                "-W",
                "ignore",
                str(HERE / "_suite_worker.py"),
                rel,
                str(partial),
            ]
            try:
                proc = subprocess.run(
                    argv,
                    check=False,
                    capture_output=True,
                    text=True,
                    timeout=args.timeout,
                    cwd=ROOT,
                )
                status = "exited" if proc.returncode == 0 else f"rc{proc.returncode}"
                tail = proc.stderr[-1500:] if proc.returncode else ""
            except subprocess.TimeoutExpired:
                status, tail = "timeout", ""
            cells = (
                [json.loads(line) for line in partial.open()]
                if partial.is_file()
                else []
            )
            append(
                out / "items.jsonl",
                {
                    "id": f"sympy-test:{rel}",
                    "source": "sympy-tests",
                    "passes": 1,
                    "status": status,
                    "cells": cells,
                    "stderr_tail": tail,
                },
            )

        return run

    todo = [f for f in files if f"sympy-test:{f}" not in done]
    print(f"{len(todo)} test files to run", flush=True)
    pool([job(f) for f in todo], args.jobs)


# sympy_benchmarks cases ------------------------------------------------------------
def cmd_bench(args):
    python = _env.python()
    meta = _env.require_checkout(python)
    repo = Path(args.repo)
    cases = json.loads(Path(args.cases).read_text())["cases"]
    out = OUT / args.name
    out.mkdir(parents=True, exist_ok=True)
    (out / "meta.json").write_text(
        json.dumps({"bela_source_commit": meta.get("source_commit"), "kind": "bench"})
    )
    done = done_ids(out / "items.jsonl")

    def job(case):
        def run():
            wait_for_gate()
            partial = (
                out
                / "partial"
                / (case["case"].replace("/", "_").replace(":", "_") + ".jsonl")
            )
            partial.parent.mkdir(exist_ok=True)
            partial.unlink(missing_ok=True)
            argv = [
                str(python),
                "-B",
                "-W",
                "ignore",
                str(HERE / "_case_worker.py"),
                str(repo),
                case["case"],
                str(partial),
            ]
            try:
                proc = subprocess.run(
                    argv,
                    check=False,
                    capture_output=True,
                    text=True,
                    timeout=args.timeout,
                    cwd=ROOT,
                )
                status = "exited" if proc.returncode == 0 else f"rc{proc.returncode}"
            except subprocess.TimeoutExpired:
                status = "timeout"
            cells = (
                [json.loads(line) for line in partial.open()]
                if partial.is_file()
                else []
            )
            append(
                out / "items.jsonl",
                {
                    "id": f"sympy-bench:{case['case']}",
                    "source": "sympy-benchmarks",
                    "passes": 1,
                    "status": status,
                    "cells": cells,
                },
            )

        return run

    todo = [c for c in cases if f"sympy-bench:{c['case']}" not in done]
    print(f"{len(todo)} benchmark cases to run", flush=True)
    pool([job(c) for c in todo], args.jobs)


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("realworld")
    p.add_argument("--sources", default="stackoverflow,stack,marimo")
    p.add_argument("--sample", type=int, default=None)
    p.add_argument("--seed", default="result-cache-v1")
    p.add_argument("--timeout", type=float, default=120.0, help="seconds per pass")
    p.add_argument("--jobs", type=int, default=3)
    p.add_argument("--name", required=True)
    p.set_defaults(func=cmd_realworld)
    p = sub.add_parser("suite")
    p.add_argument("--files", type=int, default=80)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--timeout", type=float, default=600.0, help="seconds per test file")
    p.add_argument("--jobs", type=int, default=3)
    p.add_argument("--name", required=True)
    p.set_defaults(func=cmd_suite)
    p = sub.add_parser("bench")
    p.add_argument("--repo", default=str(ROOT / "target/slow-review/sympy_benchmarks"))
    p.add_argument(
        "--cases", default=str(ROOT / "target/slow-review/bench-list-sympy_bela.json")
    )
    p.add_argument("--timeout", type=float, default=120.0)
    p.add_argument("--jobs", type=int, default=3)
    p.add_argument("--name", required=True)
    p.set_defaults(func=cmd_bench)
    p = sub.add_parser("report")
    p.add_argument("--name", action="append", required=True)
    p.add_argument("--top", type=int, default=12)
    p.set_defaults(
        func=lambda a: print(_report.render([OUT / n for n in a.name], a.top))
    )
    args = parser.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()
