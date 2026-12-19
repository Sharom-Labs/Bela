"""Collect one upstream pytest file and benchmark each item in isolation.

Import and collection are outside the timer. On single-threaded Linux workers
we fork from the collected, untested state; on other platforms the coordinator
starts a new interpreter per item. Either way, no prior test can warm an item.
"""

from __future__ import annotations

import argparse
import cProfile
import importlib.util
import json
import os
import pstats
import random
import signal
import sys
from functools import partial
from pathlib import Path
from time import perf_counter_ns, process_time_ns

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT), str(ROOT / "bench")]

from _sympy_redirect import install_redirect, native_external_test_source
from sympy_suite import (
    accept_bela_deprecation_class,
    accept_bela_deprecations,
    hypothesis_profile,
)


def load_test(base, path, engine):
    """Use the same loader and original expectations on both engines."""
    import sympy.testing.pytest as framework

    rel = path.relative_to(base).as_posix()
    name = "sympy." + ".".join(path.relative_to(base).with_suffix("").parts)
    importing = [False]
    if engine == "sympy_bela":
        install_redirect(importing)
        accept_bela_deprecations(framework)
        # The redirect returns a missing-name sentinel instead of None for
        # unknown public attributes. Pytest probes each parent package for
        # optional plugin and xunit hooks, which are not part of the math API.
        parts = name.split(".")
        for i in range(1, len(parts)):
            parent = importlib.import_module(".".join(parts[:i]))
            for hook in (
                "pytest_plugins",
                "setup_module",
                "teardown_module",
                "setUpModule",
                "tearDownModule",
            ):
                if hook not in vars(parent):
                    setattr(parent, hook, None)
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    importing[0] = True
    try:
        source = (
            native_external_test_source(rel, path.read_text(encoding="utf-8"))
            if engine == "sympy_bela"
            else None
        )
        if source is None:
            spec.loader.exec_module(module)
        else:
            exec(compile(source, str(path), "exec"), vars(module))  # noqa: S102 - reviewed import-only transport
        if engine == "sympy_bela":
            accept_bela_deprecation_class(module, rel, framework)
    finally:
        importing[0] = False
    return module


def fork_safe():
    # Python's thread count misses Rust/BLAS workers. Do not fork any process
    # with other native threads, or on platforms where we cannot check them.
    return sys.platform == "linux" and len(list(Path("/proc/self/task").glob("*"))) == 1


class Deadline(BaseException):
    pass


def expired(*_):
    raise Deadline


def isolated(run, timeout):
    # pytest may have buffered output before the fork. Do not flush a second
    # copy in the child or run inherited atexit handlers / fixture finalizers.
    pid = os.fork()
    if pid == 0:
        try:
            run()
        except BaseException:  # noqa: BLE001 - never return into the fork parent's loop
            import traceback

            traceback.print_exc()
            os._exit(1)
        os._exit(0)
    previous = signal.signal(signal.SIGALRM, expired)
    try:
        signal.setitimer(signal.ITIMER_REAL, timeout)
        _, status = os.waitpid(pid, 0)
    except Deadline:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        os.waitpid(pid, 0)
        return "timeout"
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, previous)
    if status != 0:
        return f"crash ({os.waitstatus_to_exitcode(status)})"
    return None


def profile_summary(profiler):
    stats = pstats.Stats(profiler).strip_dirs()
    # Keep both exclusive Python/native-boundary work and inclusive call paths.
    entries = [(name, values[2], values[3]) for name, values in stats.stats.items()]
    return {
        field: [
            {"call": f"{file}:{line}({name})", "ms": round(seconds * 1000, 5)}
            for (file, line, name), *times in sorted(
                entries, key=lambda row: row[column], reverse=True
            )[:6]
            if (seconds := times[column - 1]) > 0
        ]
        for field, column in (("self", 1), ("cumulative", 2))
    }


class Sweep:
    def __init__(self, args, base):
        self.args, self.base = args, base
        self.file = base / args.file
        self.select = json.loads(args.select) if args.select else {}
        self.events = Path(args.events)
        self.reports = []
        self.clock = None
        self.profiler = None
        self.seed_engine = (
            __import__("sympy_bela._random", fromlist=["seed"]).seed
            if args.engine == "sympy_bela"
            else __import__("sympy.core.random", fromlist=["seed"]).seed
        )

    def emit(self, **record):
        with self.events.open("a", encoding="utf-8") as stream:
            stream.write(json.dumps(record) + "\n")

    def pytest_pycollect_makemodule(self, module_path, parent):
        if module_path != self.file:
            return None
        sweep = self

        class UpstreamModule(pytest.Module):
            def _getobj(self):
                return load_test(sweep.base, self.path, sweep.args.engine)

        return UpstreamModule.from_parent(parent, path=module_path)

    def pytest_collectreport(self, report):
        if not report.passed:
            self.emit(
                kind="collection",
                status=report.outcome,
                detail=str(report.longrepr)[-1500:],
            )

    def pytest_runtest_logreport(self, report):
        self.reports.append(report)

    @pytest.hookimpl(wrapper=True)
    def pytest_runtest_call(self):
        cpu, wall = process_time_ns(), perf_counter_ns()
        if self.profiler is not None:
            self.profiler.enable()
        try:
            return (yield)
        finally:
            if self.profiler is not None:
                self.profiler.disable()
            self.clock = {
                "wall_ns": perf_counter_ns() - wall,
                "cpu_ns": process_time_ns() - cpu,
            }

    def measure(self, item, profile=False):
        random.seed(self.args.seed)
        self.seed_engine(self.args.seed)
        self.reports.clear()
        self.clock = None
        self.profiler = cProfile.Profile() if profile else None
        item.config.hook.pytest_runtest_protocol(item=item, nextitem=None)
        for report in self.reports:
            if not report.passed or hasattr(report, "wasxfail"):
                status = {"failed": "fail", "skipped": "skip", "passed": "pass"}[
                    report.outcome
                ]
                if hasattr(report, "wasxfail"):
                    status = "xfail" if report.skipped else "xpass"
                return {
                    "status": status,
                    "phase": report.when,
                    "detail": str(report.longrepr)[-500:],
                }
        if self.clock is None:
            return {"status": "no test body executed"}
        result = {"status": "pass", **self.clock}
        if self.profiler is not None:
            result["profile"] = profile_summary(self.profiler)
        return result

    def run_item(self, item, key):
        if vars(item.module).get("disabled", False):
            self.emit(
                kind="trial",
                id=key,
                cold={"status": "skip", "detail": "module disabled upstream"},
                warm=[],
            )
            return
        importlib.import_module(f"{self.args.engine}.core.cache").clear_cache()
        phase = self.select.get(key)
        cold = self.measure(item, profile=phase == "cold")
        warm = []
        if cold["status"] == "pass" and phase != "cold":
            for invocation in range(self.args.warm):
                warm.append(
                    self.measure(
                        item,
                        profile=phase == "warm" and invocation == self.args.warm - 1,
                    )
                )
                if warm[-1]["status"] != "pass":
                    break
        self.emit(kind="trial", id=key, cold=cold, warm=warm)

    @pytest.hookimpl(tryfirst=True)
    def pytest_runtestloop(self, session):
        prefix = self.args.file + "::"
        items = {}
        for item in session.items:
            key = prefix + item.nodeid.split("::", 1)[1]
            if key in items:
                raise RuntimeError(f"duplicate pytest id: {key}")
            if not self.select or key in self.select:
                items[key] = item
        self.emit(kind="inventory", ids=list(items))
        if self.args.direct:
            if len(items) == 1:
                ((key, item),) = items.items()
                self.run_item(item, key)
        elif not fork_safe():
            self.emit(kind="spawn")
        else:
            for key, item in items.items():
                if error := isolated(
                    partial(self.run_item, item, key), self.args.timeout
                ):
                    self.emit(kind="trial", id=key, cold={"status": error}, warm=[])
        return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("engine", choices=("sympy", "sympy_bela"))
    parser.add_argument("file")
    parser.add_argument("events")
    parser.add_argument("--config", required=True)
    parser.add_argument("--warm", type=int, required=True)
    parser.add_argument("--timeout", type=float, required=True)
    parser.add_argument("--seed", type=int, required=True)
    parser.add_argument("--select")
    parser.add_argument("--direct", action="store_true")
    parser.add_argument("--cpu", type=int)
    args = parser.parse_args()
    if args.cpu is not None:
        os.sched_setaffinity(0, {args.cpu})
    sys._running_pytest = True
    import sympy
    from sympy.external.gmpy import GROUND_TYPES

    if GROUND_TYPES != os.environ.get("SYMPY_GROUND_TYPES", "python"):
        parser.error(
            f"requested {os.environ.get('SYMPY_GROUND_TYPES')}, got {GROUND_TYPES}"
        )
    base = Path(sympy.__file__).resolve().parent
    hypothesis_profile()
    runner = Sweep(args, base)
    random.seed(args.seed)
    runner.seed_engine(args.seed)
    return pytest.main(
        [
            "-c",
            args.config,
            "--rootdir",
            str(base),
            "--noconftest",
            "--assert=plain",
            "--import-mode=importlib",
            "-p",
            "no:faulthandler",
            "-p",
            "no:terminal",
            str(runner.file),
        ],
        plugins=[runner],
    )


if __name__ == "__main__":
    sys.exit(main())
