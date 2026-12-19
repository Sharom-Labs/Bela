# /// script
# requires-python = ">=3.12"
# ///
"""Complete ordinary gate: overlap independent suites within one CPU budget.

Build the extension first, then run Python and Rust/C concurrently. Rust/C
lease one private CPU unit, with their own one-unit child pool; pytest workers
and guarded children use the remaining units dynamically. Every suite runs,
even if another suite fails. The timing report remains the final command.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import json
import os
import subprocess
import tempfile
import time
import uuid
from concurrent.futures import ThreadPoolExecutor

import slots

from just.checks import gate_record
from just.gate import nightly_coverage, nightly_impact
from just.testing import test_quick

ROOT = Path(__file__).resolve().parents[2]
RUN_DIRECTORY = None
OUTCOMES = {}


def run(command, env=None):
    if RUN_DIRECTORY is not None:
        env = dict(os.environ if env is None else env)
        env[gate_record.ENV] = str(RUN_DIRECTORY)
    code = subprocess.run(command, cwd=ROOT, env=env, check=False).returncode
    stage = (
        "build-ext"
        if command == ["just", "build-ext"]
        else "rust-build"
        if "--build-only" in command
        else Path(
            next(part for part in command if part.startswith("just/testing/test_"))
        ).stem.removeprefix("test_")
    )
    OUTCOMES[stage] = code
    return code


def native_suites():
    started = time.monotonic()
    # The outer unit accounts for all this stage's CPU use. A separate child
    # pool avoids reacquiring an already held parent unit in nested runners.
    with (
        slots.unit(),
        tempfile.TemporaryDirectory(prefix="bela-native-tests-") as local,
    ):
        env = slots.environment(1)
        env["BELA_SLOTS_LOCAL"] = local
        rust = run(
            [
                "uv",
                "run",
                "--no-sync",
                "just/testing/test_rust.py",
                "--skip-doctests",
                "--include-ignored",
            ],
            env,
        )
        print(
            f"Native stage: {time.monotonic() - started:.2f}s wall",
            flush=True,
        )
        return rust


def run_gate(pilot=None):
    started = time.monotonic()
    built = run(["just", "build-ext"])
    if built:
        return built
    # Compile the Rust tests on a full allotment first: the native stage then
    # runs them on its single unit, which cold or after a core change spent
    # minutes compiling with one job (fresh: ~1 s). This runs before the
    # gate's own allotment because it takes the machine-wide build lock, which
    # is never waited for while holding slots.
    compiled = time.monotonic()
    rust_build = run(
        [
            "uv",
            "run",
            "--no-sync",
            "just/testing/test_rust.py",
            "--skip-doctests",
            "--build-only",
        ]
    )
    print(f"Rust test build: {time.monotonic() - compiled:.2f}s", flush=True)
    inventory = os.environ.get("BELA_NIGHTLY_INVENTORY")
    nightly = bool(pilot or inventory)
    changed = () if nightly else test_quick.changed_files()
    with slots.allot(slots.TOTAL, "complete test gate", elastic=True) as count:
        env = slots.environment(count)
        if not nightly:
            env[nightly_coverage.GUARD_ENV] = json.dumps(
                nightly_coverage.guard_triggers(changed)
            )
            env.setdefault("SYMPY_SUITE_JOBS", str(max(1, count - 1)))
        with ThreadPoolExecutor(max_workers=2) as executor:
            native = executor.submit(native_suites)
            python_started = time.monotonic()
            python_args = [
                "uv",
                "run",
                "--no-sync",
                "just/testing/test_python.py",
                "--reference-mode=cached",
                "-n",
                "auto",
                "--dist",
                "loadfile",
                "--slow",
                "--prestart-guards",
            ]
            python_env = env
            if pilot:
                python_args.extend(nightly_impact.ordinary_args(pilot.files))
                python_env = pilot.ordinary_environment(env)
            elif inventory:
                python_args.extend(nightly_impact.ordinary_args(()))
                python_env = {**env, "BELA_NIGHTLY_INVENTORY": inventory}
            else:
                # Preserve the default Python roots when adding an explicit
                # tooling witness underneath the ignored directory.
                python_args.extend(
                    nightly_coverage.tooling_scope(("tests/py",), changed)
                )
            python = run(python_args, python_env)
            if pilot:
                python = pilot.finish(
                    python, time.monotonic() - python_started, RUN_DIRECTORY
                )
                OUTCOMES["python"] = python
            python_seconds = time.monotonic() - python_started
            native_code = native.result()
        report = run(["uv", "run", "--no-sync", "just/testing/test_report.py"], env)
    print(
        f"Complete gate: {time.monotonic() - started:.2f}s wall "
        f"(Python stage {python_seconds:.2f}s); "
        f"Python exit={python}, native exit={native_code}, report exit={report}",
        flush=True,
    )
    return python or native_code or report or rust_build


def main():
    global RUN_DIRECTORY
    record = gate_record.snapshot(ROOT)
    RUN_DIRECTORY = ROOT / "target" / "gate-runs" / uuid.uuid4().hex
    RUN_DIRECTORY.mkdir(parents=True, exist_ok=True)
    OUTCOMES.clear()
    record["other_failed_stages"] = ["interrupted-full-gate"]
    output = gate_record.result_path(ROOT)
    pilot = os.environ.get(nightly_impact.FLAG) == "1"
    if pilot:
        job = os.environ.get("CI_JOB_ID", "")
        run_id = job if job.isascii() and job.isdecimal() else RUN_DIRECTORY.name
        output = ROOT / "target" / "nightly-impact" / run_id / "test-gate.json"
        record["nightly_impact_pilot"] = True
    elif inventory := os.environ.get("BELA_NIGHTLY_INVENTORY"):
        output = Path(inventory).with_name("test-gate.json")
    gate_record.atomic_json(output, record)
    code = None
    try:
        if pilot:
            with nightly_impact.prepare(ROOT, output.parent) as session:
                code = run_gate(session)
        else:
            code = run_gate()
        return code
    finally:
        other = [] if code is not None else ["interrupted-full-gate"]
        for stage, status in OUTCOMES.items():
            if stage in ("python", "rust"):
                failures, unknown = gate_record.read_stage(RUN_DIRECTORY, stage, status)
                record[f"failed_{stage}"] = failures
                if unknown:
                    other.append(stage)
            elif status:
                other.append(stage)
        record["other_failed_stages"] = sorted(other)
        record["returncode"] = code
        final = gate_record.snapshot(ROOT)
        record["inputs_changed_during_gate"] = (
            final["head"] != record["head"]
            or final["worktree_hash"] != record["worktree_hash"]
        )
        record["full_gate_required"] = (
            pilot or code != 0 or record["inputs_changed_during_gate"]
        )
        gate_record.atomic_json(output, record)
        print(f"Gate result: {output}", flush=True)
        RUN_DIRECTORY = None


if __name__ == "__main__":
    raise SystemExit(main())
