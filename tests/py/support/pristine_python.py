"""Fresh children from a pristine import, never a reused test worker.

A separate broker owns a standard-library forkserver per hash seed. Oracle
children inherit only SymPy; cold-import tests inherit neither engine;
installed documentation examples can use the
suite guard's checked bela preload instead. Each example or oracle request
gets its own heap, working directory, standard streams and deadline. Neither
pytest nor the broker executes the cases. Unsupported start methods use exec.
"""

import atexit
import functools
import gc
import json
import multiprocessing
import os
import signal
import subprocess
import sys
import tempfile
import threading
import types
from pathlib import Path

try:
    import resource
except ImportError:  # Windows
    resource = None

# Set (to an int) while a cached SymPy reference is computed in a fresh,
# seeded state (reference_cache.fresh_sympy): a child started meanwhile
# seeds SymPy's generators with it, so the reference stays reproducible.
REFERENCE_SEED = None
# How many children ran a reference: such a child must not have used bela.
REFERENCE_CHILDREN = 0


# With a limit on a child's processor time, its wall clock only ends a hang:
# just before the test's own limit (300 s) would.
BACKSTOP = 280


def _limit_cpu(seconds):
    """End this process after so much time of its own. A machine that is busy,
    or a process that is stopped for a while, doesn't use it up."""
    resource.setrlimit(resource.RLIMIT_CPU, (seconds, seconds + 5))


def _limits(cpu, timeout):
    """The limits (cpu, wall clock) of a child; only the wall clock if its
    processor time can't be limited."""
    if cpu is None:
        return None, timeout
    return (None, cpu) if resource is None else (cpu, BACKSTOP)


def _check_cpu(result, cpu):
    if cpu is not None and result.returncode == -signal.SIGXCPU:
        raise subprocess.TimeoutExpired(
            result.args, cpu, output=result.stdout, stderr=result.stderr
        )
    return result


def run_limited(command, *, cpu, **kwargs):
    """``subprocess.run`` for work that takes at most ``cpu`` seconds of
    processor time (``TimeoutExpired``)."""
    cpu, timeout = _limits(cpu, None)
    if cpu is not None:
        kwargs["preexec_fn"] = functools.partial(_limit_cpu, cpu)
    return _check_cpu(subprocess.run(command, timeout=timeout, check=False, **kwargs), cpu)


def _execute(request, stdin, stdout, stderr):
    if request["cpu"] is not None:
        _limit_cpu(request["cpu"])
    preload = sys.modules.get("_suite_preload_bela")
    if request["cold"]:
        assert not ({"sympy_bela", "sympy"} & sys.modules.keys()), (
            "engine preloaded in cold child"
        )
        if not sys.flags.safe_path:
            sys.path[0] = ""  # Match the sys.path of python -c, not the broker script.
    elif preload is None:
        # multiprocessing only reseeds stdlib random, not SymPy's generators.
        from sympy.core.random import seed

        seed(request.get("rng_seed"))
        gc.freeze()
    else:
        preload.reseed()
        # The helper directories are for the broker, not installed examples.
        sys.path[:] = [path for path in sys.path if path not in _preload_paths()]
    os.environ.clear()
    os.environ.update(request["env"])
    if request["cwd"] is not None:
        os.chdir(request["cwd"])
    sys.argv = ["-c", *request["args"]]
    with (
        open(stdin, encoding="utf-8") as inp,
        open(stdout, "w", encoding="utf-8", buffering=1) as out,
        open(stderr, "w", encoding="utf-8", buffering=1) as err,
    ):
        os.dup2(inp.fileno(), 0)
        os.dup2(out.fileno(), 1)
        os.dup2(err.fileno(), 2)
        previous = sys.stdin, sys.stdout, sys.stderr
        sys.stdin, sys.stdout, sys.stderr = inp, out, err
        try:
            main = types.ModuleType("__main__")
            sys.modules["__main__"] = main
            exec(compile(request["program"], "<string>", "exec"), main.__dict__)  # noqa: S102
            if request.get("rng_seed") is not None and "sympy_bela" in sys.modules:
                raise RuntimeError("a child computing a SymPy reference ran bela")
        finally:
            # multiprocessing reports uncaught exceptions after this returns.
            sys.stdin, sys.stdout, sys.stderr = previous


def _preload_paths():
    root = Path(__file__).resolve().parents[3]
    return str(root / "bench"), str(root / "just")


def _probe_bela(writer, modules):
    preload = sys.modules.get("_suite_preload_bela")
    writer.send(
        bool(
            preload
            and preload.SAFE
            and "sympy" not in sys.modules
            and all(name in sys.modules for name in modules)
        )
    )
    writer.close()


def _bela_ready(context, modules):
    reader, writer = context.Pipe(duplex=False)
    child = context.Process(target=_probe_bela, args=(writer, modules))
    try:
        child.start()
        writer.close()
        child.join(20)
        return child.exitcode == 0 and reader.poll() and reader.recv()
    finally:
        reader.close()
        writer.close()
        if child.pid is not None:
            if child.is_alive():
                child.kill()
                child.join()
            child.close()


def _serve(preload_bela=False, modules=(), *, cold=False):
    context = multiprocessing.get_context("forkserver")
    if cold:
        preload = []
    elif preload_bela:
        # The guard's check must run last so its thread count covers every import.
        preload = [*modules, "_suite_preload_bela"]
    else:
        preload = ["sympy"]
    context.set_forkserver_preload(preload)
    if preload_bela:
        ready = _bela_ready(context, modules)
        print(json.dumps(ready), flush=True)
        if not ready:
            return
    for line in sys.stdin:
        request = json.loads(line)
        with tempfile.TemporaryDirectory(prefix="bela-pristine-") as directory:
            directory = Path(directory)
            stdin, stdout, stderr = (
                directory / stream for stream in ("stdin", "stdout", "stderr")
            )
            input_text = request.pop("input")
            if input_text is not None:
                stdin.write_bytes(input_text.encode("utf-8"))
            child = context.Process(
                target=_execute,
                args=(
                    request,
                    str(stdin) if input_text is not None else os.devnull,
                    str(stdout),
                    str(stderr),
                ),
            )
            try:
                child.start()
                child.join(request["timeout"])
                expired = child.is_alive()
                if expired:
                    child.kill()
                    child.join()
                response = {
                    "returncode": child.exitcode,
                    "expired": expired,
                    "stdout": stdout.read_text(errors="replace")
                    if stdout.exists()
                    else "",
                    "stderr": stderr.read_text(errors="replace")
                    if stderr.exists()
                    else "",
                }
            finally:
                if child.pid is not None:
                    if child.is_alive():
                        child.kill()
                        child.join()
                    child.close()
            print(json.dumps(response), flush=True)


def _import_environment(env):
    prefixes = ("BELA_", "SYMPY_", "MPMATH_", "PYTHON", "RAYON_")
    return {
        name: value
        for name, value in env.items()
        if name.startswith(prefixes) and name != "PYTHONHASHSEED"
    }


class PristinePython:
    def __init__(
        self,
        seed=None,
        *,
        preload_bela=False,
        modules=(),
        cold=False,
        force_exec=False,
    ):
        if preload_bela and cold:
            raise ValueError("a cold worker cannot preload bela")
        if modules and not preload_bela:
            raise ValueError("extra imports require the guard's checked bela preload")
        self.seed = seed if seed is not None else os.environ.get("PYTHONHASHSEED", "0")
        self.preload_bela = preload_bela
        self.cold = cold
        self.modules = tuple(modules)
        self.fallback = (
            force_exec
            or "forkserver" not in multiprocessing.get_all_start_methods()
            or (
                preload_bela
                and sys.platform == "darwin"
                and sys.version_info < (3, 12)
            )
        )
        self.process = None
        self.lock = threading.Lock()
        atexit.register(self.close)

    def close(self):
        if self.process is not None:
            self.process.stdin.close()
            try:
                self.process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()
            self.process.stdout.close()
            self.process = None

    def run(
        self,
        program,
        args=(),
        timeout=300,
        *,
        cpu=None,
        cwd=None,
        env=None,
        input_text=None,
    ):
        """Run it in a child with a limit on the wall clock, or, for a test
        about work rather than a hang, on its own processor time (``cpu``)."""
        env = dict(os.environ if env is None else env, PYTHONHASHSEED=self.seed)
        flags = ["-s", "-P"] if self.preload_bela else []
        command = [sys.executable, *flags, "-c", program, *args]
        if REFERENCE_SEED is not None:
            global REFERENCE_CHILDREN
            REFERENCE_CHILDREN += 1
        with self.lock:
            if self.process is None and not self.fallback:
                broker_env = env.copy()
                self.imported_under = _import_environment(env)
                broker = [sys.executable, *flags, str(Path(__file__).resolve())]
                if self.preload_bela:
                    broker_env["PYTHONPATH"] = os.pathsep.join(_preload_paths())
                    broker.extend(("sympy_bela", *self.modules))
                elif self.cold:
                    broker.append("cold")
                self.process = subprocess.Popen(
                    broker,
                    env=broker_env,
                    stdin=subprocess.PIPE,
                    stdout=subprocess.PIPE,
                    text=True,
                    encoding="utf-8",
                )
                if (
                    self.preload_bela
                    and self.process.stdout.readline().strip() != "true"
                ):
                    self.close()
                    self.fallback = True
            if self.fallback:
                options = {
                    "cwd": cwd,
                    "env": env,
                    "input": input_text,
                    "capture_output": True,
                    "text": True,
                    "encoding": "utf-8",
                }
                if cpu is not None:
                    return run_limited(command, cpu=cpu, **options)
                return subprocess.run(command, timeout=timeout, check=False, **options)
            cpu, timeout = _limits(cpu, timeout)
            self.process.stdin.write(
                json.dumps(
                    {
                        "program": program,
                        "args": list(args),
                        "env": env,
                        "cwd": None if cwd is None else str(cwd),
                        "input": input_text,
                        "timeout": timeout,
                        "cpu": cpu,
                        "rng_seed": REFERENCE_SEED,
                        "cold": self.cold,
                    }
                )
                + "\n"
            )
            self.process.stdin.flush()
            line = self.process.stdout.readline()
            if not line:
                raise RuntimeError("pristine Python broker exited without a result")
            result = json.loads(line)
        if result["expired"]:
            raise subprocess.TimeoutExpired(
                command, timeout, output=result["stdout"], stderr=result["stderr"]
            )
        return _check_cpu(
            subprocess.CompletedProcess(
                command, result["returncode"], result["stdout"], result["stderr"]
            ),
            cpu,
        )

    def matches(self, env):
        """Whether a child of the running server sees what a new process would.

        An import can read these variables, and the server imported once."""
        return self.process is None or _import_environment(env) == self.imported_under

    def run_script(self, path, args=(), **kwargs):
        program = """
import runpy
import sys
from pathlib import Path

script = Path(sys.argv.pop(1)).resolve()
if not sys.flags.safe_path:
    sys.path[0] = str(script.parent)
runpy.run_path(str(script), run_name="__main__")
"""
        return self.run(program, [str(path), *args], **kwargs)


@functools.cache
def _shared(modules):
    return PristinePython(preload_bela=True, modules=modules)


def run_bela(program, args=(), *, cpu=60, env=None, modules=(), **kwargs):
    """Run a program in its own process, forked after bela was imported.

    It stands for ``subprocess.run([sys.executable, "-c", program, *args])``
    where the program uses the dialect: a crash, an interrupt or a deadline
    ends only that process, and shows in the return code (or as
    ``TimeoutExpired``) as before. The import, most of a small program's
    time, happens once per pytest worker. ``cpu`` limits its processor time;
    give ``cpu=None, timeout=...`` where a hang is tested. Use a real process where startup
    itself is tested. An environment that could change the import, or another
    hash seed, gets one here.
    """
    env = dict(os.environ if env is None else env)
    runner = _shared(tuple(modules))
    seed = env.get("PYTHONHASHSEED", runner.seed)
    if seed != runner.seed or not runner.matches(env):
        runner = PristinePython(seed, preload_bela=True, force_exec=True)
    return runner.run(program, args, cpu=cpu, env=env, **kwargs)


if __name__ == "__main__":
    _serve(
        preload_bela=sys.argv[1:2] == ["sympy_bela"],
        modules=sys.argv[2:],
        cold=sys.argv[1:] == ["cold"],
    )
