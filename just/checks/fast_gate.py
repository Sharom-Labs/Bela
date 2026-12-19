# /// script
# requires-python = ">=3.12"
# ///
"""Fast merge gate (not the full Python suite).

Build serially, then overlap independent checks using the machine-wide slot
broker. Run directly with `just fast-gate`, not inside an existing slot grant.
BELA_BUILD_PRIORITY is inherited unchanged; this script never grants itself
priority. Logs and machine-readable timings live under target/fast-gate/.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from dataclasses import asdict, dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from just.gate import affected
from just.runtime._slots_build import gate_session

UV = ("uv", "run", "--no-sync")
PYFIXED = ("guards", "tooling", "parity")
QUICK = ("polys", "native", "matrices", "physics")


@dataclass(frozen=True)
class Step:
    name: str
    command: tuple[str, ...]
    phase: int
    jobs: int = 1
    build: bool = False
    after: tuple[str, ...] = ()
    delegates_slots: bool = False
    prebuild: tuple[str, ...] = ()

    def argv(self) -> list[str]:
        if self.delegates_slots:
            return list(self.command)
        return [
            *UV,
            "just/slots.py",
            *(["--build"] if self.build else []),
            "-n",
            str(self.jobs),
            "--",
            *self.command,
        ]


@dataclass(frozen=True)
class Result:
    name: str
    rc: int
    seconds: float


def parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--base", default="main", help="test-selection base (default: main)")
    p.add_argument("--serial", action="store_true", help="also serialize phase 2")
    p.add_argument(
        "--snapshot-base", help="core-snapshot baseline name or path to its .txt file"
    )
    p.add_argument(
        "--jobs",
        type=int,
        choices=(1, 2),
        default=1,
        help="slots per wrapped group; build-ext manages its own (default: 1)",
    )
    p.add_argument(
        "--log-dir", type=Path, help="override target/fast-gate/{serial,parallel}"
    )
    return p


def plan(args: argparse.Namespace, python_paths=()) -> list[Step]:
    n = args.jobs
    fixed = tuple(f"tests/py/{group}" for group in PYFIXED)
    quick = tuple(f"tests/py/{group}" for group in QUICK)
    extra = affected.uncovered_python_paths(python_paths, (*fixed, *quick))
    tests = lambda paths: (
        *UV,
        "just/testing/test_python.py",
        "-n",
        str(n),
        "--dist",
        "loadfile",
        *paths,
    )
    steps = [
        Step("tracker", ("just", "tracker", "check"), 1),
        Step("check", ("cargo", "check", "--workspace", "--all-targets"), 1, n, True),
        # build-ext itself invokes slots.py --build only if uv sync is needed.
        # Wrapping it in a grant would make its inner build lock exempt.
        Step("ext", ("just", "build-ext"), 1, n, True, delegates_slots=True),
        Step(
            "rustbuild",
            ("cargo", "test", "--workspace", "--tests", "--no-run"),
            1,
            n,
            True,
        ),
        Step(
            "rust", ("cargo", "test", "--workspace", "--tests", "--no-fail-fast"), 2, n
        ),
        Step("pyfixed", tests(fixed), 2, n),
        Step("quick", tests((*quick, *extra)), 2, n),
    ]
    if args.snapshot_base:
        steps.append(
            Step(
                "snapshot",
                ("just", "--no-deps", "core-snapshot", "--compare", args.snapshot_base),
                2,
            )
        )
    steps.extend(
        [
            Step("calls", ("just", "--no-deps", "bench-calls", "--check"), 2),
            Step("layout", (*UV, "just/checks/layout_check.py"), 2),
        ]
    )
    return steps


def base_commit(base: str) -> str:
    return subprocess.check_output(
        ["git", "rev-parse", "--verify", "--end-of-options", f"{base}^{{commit}}"],
        cwd=ROOT,
        text=True,
        encoding="utf-8",
    ).strip()


def snapshot_baseline(value: str | None) -> str | None:
    if value is None:
        return None
    source = Path(value)
    if source.suffix == ".txt" or source.is_file():
        source = source.resolve()
        unstable = source.with_suffix(".unstable")
        if not source.is_file() or not unstable.is_file():
            raise ValueError("snapshot path needs both .txt and .unstable files")
        dest = ROOT / "target/core-snapshot/fast-gate-base.txt"
        dest.parent.mkdir(parents=True, exist_ok=True)
        for src, dst in ((source, dest), (unstable, dest.with_suffix(".unstable"))):
            if src != dst:
                shutil.copyfile(src, dst)
        return "fast-gate-base"
    for suffix in ("txt", "unstable"):
        if not (ROOT / "target/core-snapshot" / f"{value}.{suffix}").is_file():
            raise ValueError(f"missing snapshot baseline {value}.{suffix}")
    return value


def run_step(step: Step, logs: Path) -> Result:
    started = time.monotonic()
    with (logs / f"{step.name}.log").open("w", encoding="utf-8") as output:
        try:
            rc = 0
            commands = []
            if step.prebuild:
                commands.append(
                    Step(step.name, step.prebuild, step.phase, step.jobs, True).argv()
                )
            commands.append(step.argv())
            for command in commands:
                output.write(json.dumps(command) + "\n")
                output.flush()
                rc = subprocess.run(
                    command,
                    cwd=ROOT,
                    stdout=output,
                    stderr=subprocess.STDOUT,
                    check=False,
                ).returncode
                if rc:
                    break
        except OSError as exc:
            output.write(f"{exc}\n")
            rc = 127
    result = Result(step.name, rc, time.monotonic() - started)
    print(f"{result.name:12} rc={rc:3} {result.seconds:9.2f}s", flush=True)
    return result


def skip_step(step: Step, logs: Path, reason: str) -> Result:
    (logs / f"{step.name}.log").write_text(f"Skipped: {reason}\n", encoding="utf-8")
    return Result(step.name, 125, 0.0)


def execute(steps: list[Step], logs: Path, serial: bool) -> list[Result]:
    results = [run_step(step, logs) for step in steps if step.phase == 1]
    phase2 = [step for step in steps if step.phase == 2]
    if any(result.rc for result in results):
        return results + [skip_step(step, logs, "phase 1 failed") for step in phase2]
    if serial:
        return results + [run_step(step, logs) for step in phase2]
    # Threads only wait for children; every child owns its own machine-wide grant.
    # No parent grant is held while waiting on the C -> ABI dependency.
    with ThreadPoolExecutor(max_workers=len(phase2)) as pool:
        futures = {}
        for step in phase2:
            dependencies = tuple(futures[name] for name in step.after)

            def task(step=step, dependencies=dependencies):
                for dependency in dependencies:
                    dependency.result()
                # Even a failed C test may leave a valid library: still check ABI.
                return run_step(step, logs)

            futures[step.name] = pool.submit(task)
        results.extend(futures[step.name].result() for step in phase2)
    return results


def main(argv: list[str] | None = None) -> int:
    p = parser()
    args = p.parse_args(argv)
    try:
        if os.environ.get("BELA_SLOTS"):
            p.error("run just fast-gate directly, not inside another CPU-slot grant")
        started = time.monotonic()
        args.base = base_commit(args.base)  # pin main even if another agent advances it
        args.snapshot_base = snapshot_baseline(args.snapshot_base)
        mode = "serial" if args.serial else "parallel"
        logs = args.log_dir or ROOT / "target/fast-gate" / mode
        logs.mkdir(parents=True, exist_ok=True)
        scoped, _ = affected.build_plan(ROOT, args.base, None, None)
        with gate_session():
            results = execute(plan(args, scoped.python_paths), logs, args.serial)
        calls = logs / "calls.log"
        matches = (
            re.findall(
                r"\b\d+ call\(s\) over budget\b",
                calls.read_text(encoding="utf-8", errors="replace"),
            )
            if calls.exists()
            else []
        )
        if not matches and any(
            result.name == "calls" and result.rc == 0 for result in results
        ):
            matches = ["0 call(s) over budget"]
        print("\nSummary: name rc seconds", flush=True)
        for result in results:
            print(f"{result.name:12} {result.rc:3} {result.seconds:9.2f}")
        for match in matches:
            print(match)
        elapsed = time.monotonic() - started
        rc = int(any(result.rc for result in results))
        summary = {
            "base": args.base,
            "mode": mode,
            "seconds": elapsed,
            "rc": rc,
            "steps": [asdict(result) for result in results],
            "calls_over_budget": matches,
        }
        (logs / "summary.json").write_text(
            json.dumps(summary, indent=2) + "\n", encoding="utf-8"
        )
        print(
            f"fast-gate {mode}: rc={rc}, wall={elapsed:.2f}s; logs: {logs}", flush=True
        )
        return rc
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        print(f"fast-gate: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
