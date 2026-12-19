"""Share SymPy, runner and bela imports; every file gets an isolated process.

The standard-library forkserver preloads SymPy, the pure runner and bela
(the import every file child starts with; see _suite_preload_bela), never
test modules. Never fork the multithreaded pytest process directly, and
never reuse tested workers. Windows/unsupported platforms use the ordinary
subprocess runner instead.
"""

import contextlib
import gc
import multiprocessing
import multiprocessing.forkserver
import os
import runpy
import subprocess
import sys
from pathlib import Path
from time import perf_counter

from just.runtime.workspace_tmp import workspace_tempdir


def supported():
    # 3.11 may stall reaping the preloaded children on macOS.
    return not (sys.platform == "darwin" and sys.version_info < (3, 12)) and (
        "forkserver" in multiprocessing.get_all_start_methods()
    )


PRELOAD = [
    "sympy",
    "sympy.testing.pytest",
    "_suite_process",
    "sympy_suite",
    "_sympy_redirect",
    "just.reference.sympy_adoptions",
]


def _probe(connection):
    runner = sys.modules.get("sympy_suite")
    sympy_bela = sys.modules.get("_suite_preload_bela")
    connection.send(
        {
            "runner": runner is not None,
            "runner_pristine": runner is None
            or not (runner.TIMES or runner.FILE_METRICS or runner.QUEUED_AT),
            "sympy": "sympy" in sys.modules,
            "testing": "sympy.testing.pytest" in sys.modules,
            "sympy_bela": any(
                name == "sympy_bela" or name.startswith("sympy_bela.") for name in sys.modules
            ),
            "bela_preload": None
            if sympy_bela is None
            else {"safe": sympy_bela.SAFE, "threads": sympy_bela.THREADS, "error": sympy_bela.ERROR},
            "hash": hash("bela-suite-preload"),
        }
    )
    connection.close()


def _execute(cmd, env, stdout, stderr, suite=None):
    # Do not rescan the inherited, Python-only SymPy heap during tests.
    # Otherwise an innocent first import can pay milliseconds of cyclic GC
    # for unrelated preloaded objects. Freeze BEFORE importing bela: its
    # objects and all test allocations remain subject to normal cyclic GC.
    # Each child exits after one file, so frozen inherited cycles are bounded
    # to that child's lifetime. Reference-counted cleanup is unaffected.
    preloaded = sys.modules.get("_suite_preload_bela")
    if preloaded is None:
        gc.freeze()
    else:
        # The server froze that heap before importing bela (preloaded).
        preloaded.reseed()
    os.environ.clear()
    os.environ.update(env)
    sys.argv = cmd
    script = cmd[0]
    # Capture native writes/crashes too, not just Python print(). Progress is
    # flushed to disk so timeout recovery can still find the last START line.
    with (
        open(stdout, "w", encoding="utf-8", buffering=1) as out,
        open(stderr, "w", encoding="utf-8", buffering=1) as err,
    ):
        os.dup2(out.fileno(), 1)
        os.dup2(err.fileno(), 2)
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            # The runner contains only Python imports/definitions. Its
            # pristine module is safe to inherit; each child still imports
            # bela and the test module afresh. Avoid recompiling the script,
            # rebuilding its globals.
            runner = sys.modules.get("sympy_suite")
            if (
                suite is not None
                and runner is not None
                and Path(script).resolve() == Path(runner.__file__).resolve()
            ):
                runner.child(*suite)
            else:
                runpy.run_path(script, run_name="__main__")


class SympyPreloader:
    def __init__(self, sympy_bela=True):
        self.context = multiprocessing.get_context("forkserver")
        self.sympy_bela = sympy_bela
        self.info = {}

    def start(self):
        """Start the server, preloading bela too when that is safe (else
        restart it with SymPy and the runner only)."""
        started = perf_counter()
        if self.sympy_bela:
            self._start(PRELOAD + ["_suite_preload_bela"])
            if (self.info.get("bela_preload") or {}).get("safe"):
                self.info["seconds"] = perf_counter() - started
                return
            refused = self.info.get("bela_preload")
            multiprocessing.forkserver._forkserver._stop()
            self._start(PRELOAD)
            self.info["bela_refused"] = refused
        else:
            self._start(PRELOAD)
        self.info["seconds"] = perf_counter() - started

    def _start(self, modules):
        self.context.set_forkserver_preload(modules)
        reader, writer = self.context.Pipe(duplex=False)
        probe = self.context.Process(target=_probe, args=(writer,))
        previous = os.environ.get("PYTHONHASHSEED")
        try:
            # Start before the runner's thread pool exists. Environment changes
            # cannot reseed a running interpreter, so seed the server itself.
            os.environ["PYTHONHASHSEED"] = "0"
            probe.start()
        finally:
            if previous is None:
                os.environ.pop("PYTHONHASHSEED", None)
            else:
                os.environ["PYTHONHASHSEED"] = previous
            writer.close()
        try:
            if not reader.poll(20):
                raise RuntimeError("SymPy preload probe timed out")
            self.info = reader.recv()
            probe.join(5)
            if probe.is_alive() or probe.exitcode:
                raise RuntimeError("SymPy preload probe failed")
            expected = subprocess.check_output(
                [sys.executable, "-c", "print(hash('bela-suite-preload'))"],
                env=dict(os.environ, PYTHONHASHSEED="0"),
                timeout=5,
            )
            preloads_bela = "_suite_preload_bela" in modules
            if (
                not self.info["sympy"]
                or not self.info["testing"]
                or (self.info["sympy_bela"] and not preloads_bela)
                or not self.info["runner_pristine"]
                or self.info["hash"] != int(expected)
            ):
                raise RuntimeError("unsafe preload state (imports or hash seed)")
        finally:
            reader.close()
            if probe.is_alive():
                probe.kill()
                probe.join()
            probe.close()

    def run(self, script, rel, skip, only, env, timeout):
        cmd = [script, "--child", rel]
        if only is not None:
            cmd += ["--only", *only]
        for name in skip:
            cmd += ["--skip", name]
        return self.run_command(cmd, env, timeout, suite=(rel, skip, only))

    def run_command(self, cmd, env, timeout, *, suite=None):
        with workspace_tempdir("bela-guard-") as directory:
            stdout, stderr = Path(directory) / "stdout", Path(directory) / "stderr"
            process = self.context.Process(
                target=_execute,
                args=(cmd, env, str(stdout), str(stderr), suite),
            )
            try:
                process.start()
                process.join(timeout)
                if process.is_alive():
                    process.kill()
                    process.join()
                    raise subprocess.TimeoutExpired(
                        cmd,
                        timeout,
                        output=stdout.read_bytes() if stdout.exists() else b"",
                        stderr=stderr.read_bytes() if stderr.exists() else b"",
                    )
                return subprocess.CompletedProcess(
                    cmd,
                    process.exitcode,
                    stdout.read_text(encoding="utf-8", errors="replace")
                    if stdout.exists()
                    else "",
                    stderr.read_text(encoding="utf-8", errors="replace")
                    if stderr.exists()
                    else "",
                )
            finally:
                if process.pid is not None:
                    if process.is_alive():
                        process.kill()
                        process.join()
                    process.close()
