# /// script
# requires-python = ">=3.12"
# ///
"""Run SymPy's own docstring examples (doctests) against bela.

Docstrings are collected from the installed SymPy's non-test modules the way
``sympy.testing.runtests`` (``bin/doctest``) collects and checks them; each
module then runs in a child process with ``sympy.*`` redirected to bela
(bench/_sympy_redirect.py, shared with bench/sympy_suite.py). ``--reference``
runs the same collection against real SymPy, the denominator.

    just sympy-doctests --reference          # real SymPy (the denominator)
    just sympy-doctests                      # bela, compared with it
    just sympy-doctests sympy.core sympy/sets/sets.py --failures
    just sympy-doctests --list-passing > passing.txt
    just sympy-doctests --json target/doctests.json

Each run is saved to target/sympy_doctests/<mode>.json; a bela run reports
its pass rate relative to the saved reference run.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import os
import subprocess
import time
import traceback
from concurrent.futures import ThreadPoolExecutor

import slots

from just.reference._sympy_doctest_report import assemble, compare, print_summary

ROOT = Path(__file__).resolve().parents[2]
CHILD = Path(__file__).resolve().parents[2] / "just/reference/_sympy_doctest_child.py"
SAVED = ROOT / "target" / "sympy_doctests"


def project_python() -> str:
    """The project environment's interpreter (this script may run in uv's
    isolated script environment, without SymPy or bela)."""
    env = dict(os.environ)
    env.pop("VIRTUAL_ENV", None)
    out = subprocess.run(
        ["uv", "run", "--no-sync", "python", "-c", "import sys; print(sys.executable)"],
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
        check=True,
        encoding="utf-8",
    )
    return out.stdout.strip()


def list_modules(python: str) -> list[dict]:
    out = subprocess.run(
        [python, "-W", "ignore::SyntaxWarning", str(CHILD), "--list"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
        encoding="utf-8",
    )
    return [
        json.loads(line) for line in out.stdout.splitlines() if line.startswith("{")
    ]


def selected(module: dict, filters: list[str]) -> bool:
    """A filter is a dotted module prefix (sympy.core) or part of a path."""
    if not filters:
        return True
    name, path = module["module"], Path(module["file"]).as_posix()
    for f in filters:
        dotted = f.removesuffix(".py").replace("/", ".")
        if dotted.partition(".")[0] != "sympy":
            dotted = "sympy." + dotted
        if (
            name == dotted
            or name.startswith(dotted + ".")
            or f.replace("\\", "/") in path
        ):
            return True
    return False


def read_records(out: Path) -> list[dict]:
    if not out.exists():
        return []
    return [
        json.loads(line)
        for line in out.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]


def run_modules(
    python, names, mode, out_dir, timeout, module_timeout, launcher=None
) -> dict:
    """Run modules in one child process (restarting past a hung or crashed
    docstring); each module's results."""
    outs = {name: out_dir / f"{name}.jsonl" for name in names}
    for out in outs.values():
        out.unlink(missing_ok=True)
    env = slots.limit_threads(dict(os.environ, PYTHONHASHSEED="0"))
    env.pop("VIRTUAL_ENV", None)
    started = time.perf_counter()
    notes = {name: [] for name in names}
    pending = list(names)
    while pending:
        cmd = [str(CHILD), "--mode", mode]
        for name in pending:
            cmd += ["--module", name, "--out", str(outs[name])]
        cmd += ["--timeout", str(timeout)]
        with slots.unit():  # one of this run's CPU slots per child
            try:
                deadline = module_timeout * len(pending)
                if launcher is not None:
                    p = launcher.run_command(cmd, env, deadline)
                else:
                    p = subprocess.run(
                        [python, *cmd],
                        cwd=ROOT,
                        env=env,
                        capture_output=True,
                        text=True,
                        timeout=deadline,
                        check=False,
                        encoding="utf-8",
                    )
                problem = (
                    None
                    if p.returncode == 0
                    else (
                        f"crashed (exit {p.returncode}): "
                        + ((p.stderr.strip().splitlines() or ["?"])[-1])[:300]
                    )
                )
            except subprocess.TimeoutExpired:
                problem = f"hung (module killed after {module_timeout}s)"
        if problem is None:
            break
        # The modules not done yet; the first one is where the child died.
        pending = [
            n
            for n in pending
            if not any(r["type"] == "done" for r in read_records(outs[n]))
        ]
        if not pending:
            break
        current = pending[0]
        records = read_records(outs[current])
        finished = {r["name"] for r in records if r["type"] in ("end", "skip", "hung")}
        begun = [r["name"] for r in records if r["type"] == "start"]
        if not begun or begun[-1] in finished:
            notes[current].append(problem)  # outside any docstring: give it up
            pending.pop(0)
            continue
        with outs[current].open("a", encoding="utf-8") as f:
            f.write(
                json.dumps({"type": "hung", "name": begun[-1], "reason": problem})
                + "\n"
            )
    seconds = (time.perf_counter() - started) / len(names)
    return {
        name: {
            "records": read_records(outs[name]),
            "notes": notes[name],
            "seconds": seconds,
        }
        for name in names
    }


def guarded_run(python, names, *args) -> dict:
    """run_modules, reporting a runner (not doctest) failure per module."""
    try:
        return run_modules(python, names, *args)
    except Exception as e:  # noqa: BLE001
        traceback.print_exc()
        return {
            name: {"records": [], "notes": [f"runner error: {e!r}"], "seconds": 0.0}
            for name in names
        }


def doctest_preloader():
    if os.environ.get("BELA_SUITE_STARTUP") == "subprocess":
        return None
    sys.path.insert(0, str(ROOT / "bench"))
    from _suite_process import SympyPreloader, supported

    if supported():
        # Discover docstrings with real SymPy before importing bela, just as
        # the subprocess path does. Only share the upstream import here.
        launcher = SympyPreloader(sympy_bela=False)
        try:
            with slots.unit():
                launcher.start()
        except (OSError, RuntimeError, EOFError, subprocess.SubprocessError) as e:
            print(f"SymPy doctest preload unavailable: {e}", file=sys.stderr)
        else:
            return launcher
    return None


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument(
        "modules", nargs="*", help="module filters: sympy.core, core/add.py, ..."
    )
    ap.add_argument("--python", help="Python executable for collection and examples")
    ap.add_argument("--reference", action="store_true", help="run against real SymPy")
    ap.add_argument("--json", metavar="PATH", help="write per-docstring results here")
    ap.add_argument(
        "--list-passing",
        action="store_true",
        help="print passing docstring IDs, one per line",
    )
    ap.add_argument(
        "--failures", action="store_true", help="print each failing docstring"
    )
    ap.add_argument(
        "--jobs",
        type=int,
        default=0,
        help="parallel modules (default: a fair share of the CPU slots)",
    )
    ap.add_argument(
        "--batch",
        type=int,
        default=1,
        help="modules per child process (as bin/doctest, sharing one process)",
    )
    ap.add_argument("--timeout", type=int, default=30, help="seconds per example")
    ap.add_argument(
        "--module-timeout", type=int, default=600, help="seconds per module attempt"
    )
    ap.add_argument("--work-dir", type=Path, help="directory for batch progress files")
    ap.add_argument(
        "--preload",
        action="store_true",
        help="share SymPy imports via forkserver when running in the project Python",
    )
    args = ap.parse_args()
    mode = "reference" if args.reference else "sympy_bela"
    python = args.python or project_python()
    modules = [m for m in list_modules(python) if selected(m, args.modules)]
    if not modules:
        ap.error("no SymPy module matches the filters")
    out_dir = args.work_dir or SAVED / mode
    out_dir.mkdir(parents=True, exist_ok=True)
    try:
        history = json.loads((SAVED / f"{mode}.json").read_text(encoding="utf-8"))[
            "seconds"
        ]
    except (OSError, ValueError, KeyError):
        history = {}
    order = sorted(modules, key=lambda m: -history.get(m["module"], m["size"] / 50_000))
    started = time.perf_counter()
    with (
        slots.allot(args.jobs or None, "SymPy doctests") as jobs,
        ThreadPoolExecutor(max_workers=jobs) as ex,
    ):
        launcher = None
        if (
            args.preload
            and Path.cwd() == ROOT
            and os.path.abspath(python) == os.path.abspath(sys.executable)
        ):
            launcher = doctest_preloader()
        # Batches are fixed runs of consecutive modules (by name), so that
        # what a module's doctests see from the ones before is repeatable.
        names = [m["module"] for m in order]
        if args.batch > 1:
            names.sort()
        batches = [names[i : i + args.batch] for i in range(0, len(names), args.batch)]
        futures = [
            ex.submit(
                guarded_run,
                python,
                batch,
                mode,
                out_dir,
                args.timeout,
                args.module_timeout,
                launcher,
            )
            for batch in batches
        ]
    done = {}
    for f in futures:
        done.update(f.result())
    raw = {name: done[name] for name in sorted(done)}
    result = assemble(raw, mode)
    result["wall_seconds"] = time.perf_counter() - started
    if not args.modules and args.batch == 1:
        (SAVED / f"{mode}.json").write_text(
            json.dumps(result, indent=1), encoding="utf-8", newline="\n"
        )
    if args.json:
        Path(args.json).write_text(
            json.dumps(result, indent=1), encoding="utf-8", newline="\n"
        )
    if args.list_passing:
        for doc in result["docstrings"]:
            if doc["status"] == "pass":
                print(doc["id"])
        return
    reference = None
    if mode == "sympy_bela":
        try:
            reference = json.loads(
                (SAVED / "reference.json").read_text(encoding="utf-8")
            )
        except (OSError, ValueError):
            pass
    print_summary(result, compare(result, reference), failures=args.failures)


if __name__ == "__main__":
    sys.exit(main())
