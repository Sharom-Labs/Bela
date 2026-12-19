# /// script
# requires-python = ">=3.12"
# ///
"""Run pytest with reference caching enabled and a fixed startup hash seed.

All other arguments go to pytest. --reference-mode=live bypasses the cache;
--reference-mode=refresh recomputes reference answers. Only cache-enabled
comparison modules reuse reference answers. Separately, the two upstream guards
reuse successful runs on identical inputs in cached mode; live runs bypass
that cache and refresh runs recompute it.
`-n auto` / `-n N` asks for that many machine-wide CPU slots (just/slots.py);
pytest runs with as many xdist workers as it gets. --prestart-guards (the
complete gate, which runs every test) starts the two upstream guards' runs
beside pytest instead of in their first test, while the workers still
collect (just/testing/_guard_prestart.py, tests/py/support/guard_runs.py).
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import os
import subprocess
import uuid

import slots

from just.runtime.portable import kill_tree
from just.testing.pytest_slow import scoped_slow_files

ROOT = Path(__file__).resolve().parents[2]


def workers(args: list[str]) -> tuple[int, list[str]]:
    """The -n request (auto: every CPU; none: 1) and a setter for k workers."""
    for i, arg in enumerate(args):
        for flag in ("-n", "--numprocesses"):
            if arg == flag and i + 1 < len(args):
                value, rest = args[i + 1], args[:i] + args[i + 2 :]
            elif arg.startswith(flag) and arg != flag:
                value, rest = arg[len(flag) :].lstrip("="), args[:i] + args[i + 1 :]
            else:
                continue
            want = slots.TOTAL if value in ("auto", "logical") else int(value)
            return want, rest
    return 0, args


def split_paths(args: list[str]) -> list[str]:
    """Test paths joined into one argument, as their separate arguments.

    zsh passes an unquoted `$FILES` as one argument. As no such file exists,
    pytest then loads no conftest and reports the conftest's own options
    (`unrecognized arguments: --reference-mode=cached`), not the path.
    """
    out = []
    for arg in args:
        paths = arg.split()
        joined = len(paths) > 1 and all(
            (ROOT / path.split("::", 1)[0]).exists() for path in paths
        )
        out += paths if joined else [arg]
    return out


def run_pytest(argv):
    parser = argparse.ArgumentParser(description=__doc__, add_help=False)
    parser.add_argument(
        "--reference-mode",
        choices=("cached", "live", "refresh"),
        default="cached",
        type=lambda value: value.removeprefix("reference_mode="),
    )
    # --prestart-guards starts both guard runs; =suite or =doctests only one
    # (the others' fixtures compute their own); =none just gives the session
    # one run id, so its workers share example results.
    parser.add_argument(
        "--prestart-guards", nargs="?", const="suite,doctests", default=None
    )
    parser.add_argument(
        "--stable-main",
        action="store_true",
        help="use a spawn-safe entry with isolated CLI arguments for tooling tests",
    )
    args, extra = parser.parse_known_args(argv)
    want, extra = workers(split_paths(extra))
    # xdist fixes its worker count at process startup. A fixed private pool
    # keeps that count equal to the actual grant throughout the session.
    with slots.allot(max(want, 1), "pytest " + " ".join(argv)) as k:
        env = slots.environment(k, dict(os.environ, PYTHONHASHSEED="0"))
        # The dependency-free runner may be in uv's isolated script environment;
        # pytest must instead use the project's already-built environment.
        # The repo root makes the `just.<area>.<module>` plugins importable.
        env.pop("VIRTUAL_ENV", None)
        env["BELA_GUARD_CACHE_MODE"] = args.reference_mode
        env["PYTHONPATH"] = os.pathsep.join(
            filter(None, [str(ROOT), str(ROOT / "just"), env.get("PYTHONPATH")])
        )
        print(
            f"SymPy reference mode: {args.reference_mode} (cache-enabled tests only); "
            f"{k} CPU slot(s)",
            flush=True,
        )
        prestarted = (
            prestart_guards(
                env,
                extra,
                scheduled_guards(env, extra, guard_names(args.prestart_guards)),
            )
            if args.prestart_guards is not None
            else []
        )
        try:
            return run_session(args, want, k, extra, env)
        finally:
            finish(prestarted)


def suite_mode(extra: list[str]) -> str:
    """pytest's --sympy-suite-mode among the arguments (default guarded)."""
    for i, arg in enumerate(extra):
        if arg.startswith("--sympy-suite-mode="):
            return arg.split("=", 1)[1]
        if arg == "--sympy-suite-mode" and i + 1 < len(extra):
            return extra[i + 1]
    return "guarded"


def project_python(env) -> str:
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


def guard_names(value: str) -> list[str]:
    """The guard runs a --prestart-guards value names."""
    names = [n for n in value.split(",") if n and n != "none"]
    unknown = sorted(set(names) - {"suite", "doctests"})
    if unknown:
        sys.exit(f"--prestart-guards: unknown guard(s) {', '.join(unknown)}")
    return names


def scheduled_guards(env, extra, names):
    """Don't prestart a costly guard whose pytest cases will be deselected."""
    if "--slow" in extra:
        return names
    changed = scoped_slow_files(env)
    requested = {
        str((ROOT / arg.split("::", 1)[0]).resolve()) for arg in extra if "::" in arg
    }
    return [
        name
        for name in names
        if (path := f"tests/py/guards/test_sympy_{name}.py") in changed
        or str((ROOT / path).resolve()) in requested
    ]


def prestart_guards(env, extra, names=("suite", "doctests")) -> list:
    """Start the named guard runs (SymPy suite, doctests) for this session
    (env gains the run's id and where their results go); those guards'
    fixtures wait for them, the others compute their own (`started.json`
    lists what was started)."""
    # Prestarted guards run outside pytest, before conftest can set this.
    # Use the same ground types as the worker that consumes the results.
    env.setdefault("SYMPY_GROUND_TYPES", "python")
    run_id = uuid.uuid4().hex
    directory = ROOT / "target" / "test-metrics" / run_id / "guards"
    directory.mkdir(parents=True, exist_ok=True)
    (directory / "started.json").write_text(
        json.dumps(sorted(names)), encoding="utf-8", newline="\n"
    )
    env["BELA_REFERENCE_RUN_ID"] = run_id
    env["BELA_GUARD_PRESTART"] = str(directory)
    if not names:
        return []
    python = project_python(env)
    script = str(ROOT / "just" / "testing/_guard_prestart.py")
    commands = []
    if "suite" in names:
        suite = [python, script, "suite", str(directory), "--run-id", run_id]
        suite += ["--mode", suite_mode(extra)]
        commands.append(suite + (["--slow"] if "--slow" in extra else []))
    if "doctests" in names:
        commands.append([python, script, "doctests", str(directory)])
    return [subprocess.Popen(cmd, cwd=ROOT, env=env) for cmd in commands]


def finish(prestarted, grace: float = 60) -> None:
    """Prestarted runs end when their results are written, before their
    guard tests finish; one pytest never waited for (it stopped early) is
    stopped."""
    for process in prestarted:
        try:
            process.wait(grace)
        except subprocess.TimeoutExpired:
            kill_tree(process)
            process.wait()


def run_session(args, want, k, extra, env):
    return subprocess.run(
        [
            "uv",
            "run",
            "--no-sync",
            *(
                ["python", "just/testing/_pytest_main.py"]
                if getattr(args, "stable_main", False)
                else ["pytest"]
            ),
            "-p",
            "just.testing.pytest_progress",
            "-p",
            "just.testing.pytest_durations",
            *(
                ["-p", "just.testing.pytest_gate_record"]
                if env.get("BELA_GATE_RUN_DIR")
                else []
            ),
            *(
                ["-p", "just.testing.pytest_timeline"]
                if env.get("BELA_TEST_TIMELINE_DIR")
                else []
            ),
            f"--reference-mode={args.reference_mode}",
            # Every run reports its slowest tests; pass --durations to change it.
            *(
                []
                if any(a.startswith("--durations") for a in extra)
                else ["--durations=20"]
            ),
            *(["-n", str(k)] if want else []),
            *extra,
        ],
        cwd=ROOT,
        env=env,
        check=False,
    ).returncode


if __name__ == "__main__":
    sys.exit(run_pytest(sys.argv[1:]))
