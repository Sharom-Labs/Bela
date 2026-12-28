"""Run SymPy's own test files against bela.

Each test file runs in a subprocess with its ``sympy.*`` imports redirected
to bela: a name bela provides resolves to the bela object, and any other
name to a placeholder that fails when used. Tests that only touch supported
features can then pass, and the rest fail individually. ``sympy.testing``
stays SymPy's own (``raises``, ``XFAIL``, ...).

    uv run bench/sympy_suite.py core/tests/test_basic.py printing/tests/test_str.py
    uv run bench/sympy_suite.py --all --list-passing > passing.txt
    uv run bench/sympy_suite.py core/tests/test_symbol.py --only test_Symbol

Full-file execution remains the default for discovery. The pytest regression
check requests only its guarded names, with explicit full-file fallbacks.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "just"))


import argparse
import inspect
import json
import math
import os
import subprocess
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor

# Seconds per test (generous: the machine is often busy). The guard raises
# it with SYMPY_SUITE_TIMEOUT: it checks results, not a time budget.
TIMEOUT = 30

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "just"))
import slots

# One of the command's CPU slots (just/slots.py) per file/preloader child.
worker_slot = slots.unit


# Wall time of each test that ran, by file: {file: {test: seconds}}.
TIMES: dict[str, dict[str, float]] = {}
FILE_METRICS: dict[str, dict] = {}
RUN_STARTED: float | None = None
QUEUED_AT: dict[str, float] = {}
STARTUP_BACKEND = "subprocess"
FILE_TIMEOUT = 600  # seconds before a test file's child is killed
PRELOAD_INFO = {}


def log_crash(path: str, stderr: str) -> None:
    """Keep a crashed file child's whole stderr (its traceback) in
    target/sympy_suite_crashes.log: the result keeps only the last line."""
    log = Path(__file__).resolve().parent.parent / "target" / "sympy_suite_crashes.log"
    try:
        log.parent.mkdir(exist_ok=True)
        with log.open("a", encoding="utf-8") as f:
            f.write(f"=== {time.strftime('%Y-%m-%d %H:%M:%S')} {path}\n{stderr}\n")
    except OSError:
        pass


# Longer lists of test names go to the child in a file.
LONGEST_NAMES = 20_000


def run_file(
    path: str, only: list[str] | None = None, *, launcher=None, key=None
) -> dict:
    """Run one test file in a subprocess; returns {test name: outcome}.

    ``only=None`` runs the full file; an empty list runs no test functions.
    A test that hangs where SIGALRM can't interrupt it (inside native code)
    is recorded as failed, and the file runs again without it. ``key``
    (default ``path``) is where its TIMES and FILE_METRICS go.
    """
    key = path if key is None else key
    TIMES.pop(key, None)
    FILE_METRICS.pop(key, None)
    file_started = time.perf_counter()
    epoch = RUN_STARTED if RUN_STARTED is not None else file_started
    queued = QUEUED_AT.get(key, file_started)
    attempts = []
    pool_wait = child_seconds = 0.0
    env = slots.limit_threads(dict(os.environ, PYTHONHASHSEED="0"))
    skip: list[str] = []
    hung: dict = {}
    while True:
        cmd = [sys.executable, __file__, "--child", path]
        names = None
        if only is not None and sum(map(len, only)) > LONGEST_NAMES:
            # Windows allows 32,767 characters for a whole command line.
            with tempfile.NamedTemporaryFile(
                "w", encoding="utf-8", suffix=".json", delete=False
            ) as names:
                json.dump(only, names)
            cmd += ["--only-from", names.name]
        elif only is not None:
            cmd += ["--only", *only]
        for s in skip:
            cmd += ["--skip", s]
        waiting = time.perf_counter()
        try:
            with worker_slot():
                child_env = env
                acquired = time.perf_counter()
                pool_wait += acquired - waiting
                try:
                    if launcher is None:
                        p = subprocess.run(
                            cmd,
                            capture_output=True,
                            text=True,
                            env=child_env,
                            check=False,
                            timeout=FILE_TIMEOUT,
                            encoding="utf-8",
                        )
                    else:
                        p = launcher.run(
                            str(Path(__file__).resolve()),
                            path,
                            tuple(skip),
                            only,
                            child_env,
                            timeout=FILE_TIMEOUT,
                        )
                finally:
                    finished = time.perf_counter()
                    child_seconds += finished - acquired
                    attempts.append(
                        {
                            "waiting_seconds": waiting - epoch,
                            "acquired_seconds": acquired - epoch,
                            "finished_seconds": finished - epoch,
                        }
                    )
        except subprocess.TimeoutExpired as e:
            out = e.stdout or ""
            out = out.decode() if isinstance(out, bytes) else out
            err = e.stderr or ""
            err = err.decode(errors="replace") if isinstance(err, bytes) else err
            if "Thread 0x" in err or "Current thread" in err:
                # The child's faulthandler dump: where the file hung.
                print(
                    f"{path}: timed out; child stacks:\n{err[-4000:]}", file=sys.stderr
                )
            started = [
                l[len("START ") :] for l in out.splitlines() if l.startswith("START ")
            ]
            if not started or started[-1] in skip:
                return {**hung, "<import>": "crash: the file timed out"}
            skip.append(started[-1])
            hung[started[-1]] = "fail: hung (killed after the file timed out)"
            continue
        finally:
            if names is not None:
                os.unlink(names.name)
            FILE_METRICS[key] = {
                "wall_seconds": time.perf_counter() - file_started,
                "pool_wait_seconds": pool_wait,
                "child_seconds": child_seconds,
                "queued_seconds": queued - epoch,
                "started_seconds": file_started - epoch,
                "finished_seconds": time.perf_counter() - epoch,
                "queue_wait_seconds": max(0.0, file_started - queued),
                "attempts": attempts,
            }
        for line in p.stdout.splitlines():
            if line.startswith("STARTUP "):
                FILE_METRICS[key].update(json.loads(line[len("STARTUP ") :]))
            if line.startswith("TIMES "):
                TIMES[key] = json.loads(line[len("TIMES ") :])
        for line in reversed(p.stdout.splitlines()):
            if line.startswith("RESULTS "):
                return {**json.loads(line[len("RESULTS ") :]), **hung}
        err = p.stderr.strip().splitlines() or ["?"]
        log_crash(path, p.stderr)
        return {"<import>": "crash: " + err[-1]}


def file_priority(file, root, selected, history):
    """Scheduling hints only: no test result is reused or test order changed."""
    times = history.get(file)
    if isinstance(times, dict):
        names = None if selected is None else selected[file]
        values = times.values() if names is None else (times.get(n, 0) for n in names)
        return sum(
            value
            for value in values
            if isinstance(value, (int, float)) and math.isfinite(value) and value > 0
        )
    # With no usable history, keep the previous file-size heuristic.
    return (root / file).stat().st_size / 100_000 if (root / file).exists() else 0


def run_files(
    files: list[str],
    jobs: int | None = None,
    *,
    selected: dict[str, list[str] | None] | None = None,
    history: dict | None = None,
    startup: str | None = None,
) -> dict[str, dict]:
    """Run test files in parallel; returns {file: run_file(file)} in order.

    ``jobs`` defaults to $SYMPY_SUITE_JOBS, else the command's CPU slots. The biggest
    files start first (using prior measured durations when available), so a slow
    one doesn't trail at the end. ``selected``
    maps every file to requested names (None means full-file execution).
    """
    global RUN_STARTED
    RUN_STARTED = time.perf_counter()
    QUEUED_AT.clear()
    TIMES.clear()
    FILE_METRICS.clear()
    jobs = jobs or int(os.environ.get("SYMPY_SUITE_JOBS", "0")) or None
    # Inside pytest the command's allotment is inherited; run directly, the
    # suite takes its own share of the machine-wide CPU slots.
    explicit = jobs is not None
    with slots.allot(jobs, "SymPy suite", elastic=True) as jobs:
        # Each child waits for a unit of the pool, which an elastic
        # allotment grows: start enough threads to use all of it.
        return _run_files(
            files, jobs if explicit else slots.ceiling(jobs), selected, history, startup
        )


def _run_files(files, jobs, selected, history, startup):
    global STARTUP_BACKEND, PRELOAD_INFO
    startup = startup or os.environ.get("BELA_SUITE_STARTUP", "auto")
    if startup not in {"auto", "subprocess", "forkserver"}:
        raise ValueError(f"unknown guard startup backend: {startup}")
    STARTUP_BACKEND, PRELOAD_INFO = "subprocess", {}
    launcher = None
    if startup != "subprocess":
        try:
            from _suite_process import SympyPreloader, supported

            if supported():
                candidate = SympyPreloader()
                with worker_slot():
                    candidate.start()
                launcher = candidate
                STARTUP_BACKEND, PRELOAD_INFO = "forkserver", candidate.info
            elif startup == "forkserver":
                raise RuntimeError("forkserver is unavailable on this platform")
        except (
            ImportError,
            OSError,
            RuntimeError,
            EOFError,
            subprocess.SubprocessError,
        ) as error:
            if startup == "forkserver":
                raise
            PRELOAD_INFO = {"fallback": str(error)}
    root = sympy_root()
    if history is None:
        try:
            history = json.loads(
                (
                    Path(__file__).resolve().parent.parent
                    / "target"
                    / "suite_times.json"
                ).read_text(encoding="utf-8")
            )
        except (OSError, ValueError):
            history = {}
    if not isinstance(history, dict):
        history = {}
    # (priority, file, part key or None, names) per child.
    work = []
    for f in files:
        names = None if selected is None else selected[f]
        times = history.get(f)
        parts = (
            split_names(names, times, jobs)
            if names is not None and isinstance(times, dict)
            else [names]
        )
        if len(parts) == 1:
            work.append((file_priority(f, root, selected, history), f, None, names))
            continue
        for i, part in enumerate(parts):
            seconds = sum(test_seconds(times, n) for n in part)
            work.append((seconds, f, (f, i), part))
    work.sort(key=lambda w: -w[0])
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        futures = {}
        for _, f, key, names in work:
            QUEUED_AT[key or f] = time.perf_counter()
            options = {"launcher": launcher} if launcher else {}
            if key is not None:
                options["key"] = key
            futures[key or f] = pool.submit(run_file, f, names, **options)
    results = {}
    for _, f, key, _ in work:
        if key is None:
            results[f] = futures[f].result()
        else:
            results.setdefault(f, {}).update(futures[key].result())
            merge_part(f, key)
    return {f: results[f] for f in files}


# A guarded file whose selected tests took longer than this in the last run
# (target/suite_times.json) runs as several children, so one slow file
# doesn't bound the guard's wall time. Each child imports the file afresh,
# as every file child does, and runs its share of the names in definition
# order.
SPLIT_SECONDS = 8.0


def test_seconds(times: dict, name: str) -> float:
    value = times.get(name, 0)
    ok = isinstance(value, (int, float)) and math.isfinite(value) and value > 0
    return value if ok else 0.0


def split_names(names: list[str], times: dict, jobs: int) -> list[list[str]]:
    """Share ``names`` among children by their last durations: longest first
    to the least loaded child (scheduling only; no result is reused)."""
    total = sum(test_seconds(times, n) for n in names)
    count = min(len(names), jobs, math.ceil(total / SPLIT_SECONDS))
    if count <= 1:
        return [names]
    loads = [0.0] * count
    parts: list[list[str]] = [[] for _ in range(count)]
    for name in sorted(names, key=lambda n: -test_seconds(times, n)):
        i = loads.index(min(loads))
        parts[i].append(name)
        loads[i] += test_seconds(times, name)
    order = {name: i for i, name in enumerate(names)}
    return [sorted(part, key=order.__getitem__) for part in parts if part]


def merge_part(path: str, key) -> None:
    """Fold one part's TIMES and FILE_METRICS into its file's."""
    TIMES.setdefault(path, {}).update(TIMES.pop(key, {}))
    part = FILE_METRICS.pop(key, None)
    if part is None:
        return
    merged = FILE_METRICS.get(path)
    if merged is None:
        FILE_METRICS[path] = {**part, "parts": 1}
        return
    for stage, value in part.items():
        if stage.endswith("_seconds") and stage not in FIRST_LAST:
            merged[stage] = merged.get(stage, 0.0) + value
    for stage, pick in FIRST_LAST.items():
        merged[stage] = pick(merged[stage], part[stage])
    merged["wall_seconds"] = merged["finished_seconds"] - merged["started_seconds"]
    merged["attempts"] += part["attempts"]
    merged["parts"] += 1


# Per-file metrics that are points in time: the first or last part's.
FIRST_LAST = {
    "wall_seconds": max,
    "queued_seconds": min,
    "started_seconds": min,
    "finished_seconds": max,
    "queue_wait_seconds": min,
}


def all_test_files() -> list[str]:
    """Every test file of the installed SymPy, relative to the package,
    except those of ``sympy.testing`` and ``sympy.external``: those stay
    SymPy's own here (see _sympy_redirect), so they would test SymPy."""
    root = sympy_root()
    files = (p.relative_to(root).as_posix() for p in root.rglob("tests/test_*.py"))
    return sorted(f for f in files if not f.startswith(("testing/", "external/")))


def sympy_root() -> Path:
    """The installed SymPy package directory, without importing SymPy here."""
    out = subprocess.run(
        [
            sys.executable,
            "-c",
            "import importlib.util as u; print(u.find_spec('sympy').origin)",
        ],
        capture_output=True,
        text=True,
        check=True,
        encoding="utf-8",
    )
    return Path(out.stdout.strip()).parent


# -- the child process ---------------------------------------------------------


def accept_bela_deprecations(sympy_pytest) -> None:
    """Make ``warns_deprecated_sympy`` accept bela's
    ``SymPyDeprecationWarning`` as well as SymPy's (bela can't warn with
    SymPy's class, and ``sympy.utilities`` stays SymPy's own)."""
    from sympy.utilities.exceptions import SymPyDeprecationWarning as theirs
    from sympy_bela.sympy.utilities.exceptions import SymPyDeprecationWarning as ours

    class Either(type):
        def __subclasscheck__(cls, sub):
            return issubclass(sub, (theirs, ours))

        def __instancecheck__(cls, obj):
            return isinstance(obj, (theirs, ours))

    class SymPyDeprecationWarning(DeprecationWarning, metaclass=Either):
        pass

    sympy_pytest.SymPyDeprecationWarning = SymPyDeprecationWarning


# (module, class) of exceptions in SymPy's kept packages that bela raises
# as its own class.
KEPT_EXCEPTIONS = (("utilities.misc", "Undecidable"),)


def accept_bela_deprecation_class(mod, rel: str, sympy_pytest) -> None:
    """A test file that passes SymPy's ``SymPyDeprecationWarning`` itself
    to ``warns()`` gets the class that also accepts bela's. Not for
    ``utilities`` tests: they test SymPy's own (real) helpers, and SymPy's
    code builds that class, so it isn't replaced in its module."""
    from sympy.utilities.exceptions import SymPyDeprecationWarning as theirs

    if rel.startswith("utilities/"):
        return
    if getattr(mod, "SymPyDeprecationWarning", None) is theirs:
        mod.SymPyDeprecationWarning = sympy_pytest.SymPyDeprecationWarning
    # Exceptions bela raises as its own class, which a test imports from
    # SymPy's kept utilities: the test names bela's class instead.
    import importlib

    for module, name in KEPT_EXCEPTIONS:
        real = getattr(importlib.import_module(f"sympy.{module}"), name, None)
        if real is not None and getattr(mod, name, None) is real:
            ours = getattr(
                importlib.import_module(f"sympy_bela.sympy.{module}"), name, None
            )
            if ours is not None:
                setattr(mod, name, ours)


def accept_raises_arguments(sympy_pytest) -> None:
    """Give SymPy's fallback ``raises`` pytest's ``raises(exc, func,
    *args, **kwargs)`` form: under pytest SymPy uses pytest's, which some
    tests rely on, but this child runs without pytest."""
    original = sympy_pytest.raises

    def raises(expected, code=None, *args, **kwargs):
        if args or kwargs:
            return original(expected, lambda: code(*args, **kwargs))
        return original(expected, code)

    sympy_pytest.raises = raises


def param_cases(fn) -> list[dict] | None:
    """The argument sets of a ``@pytest.mark.parametrize``d test (``None``
    when it isn't one); a ``pytest.param`` case's marks under ``"marks"``."""
    marks = [m for m in getattr(fn, "pytestmark", []) if m.name == "parametrize"]
    if not marks:
        return None
    cases: list[dict] = [{"args": {}, "marks": ()}]
    for m in marks:
        names, values = m.args[0], m.args[1]
        if isinstance(names, str):
            names = [n.strip() for n in names.split(",") if n.strip()]
        new = []
        for c in cases:
            for v in values:
                vmarks: tuple = ()
                if hasattr(v, "values") and hasattr(v, "marks"):  # pytest.param
                    vmarks, v = tuple(v.marks), v.values
                elif len(names) == 1:
                    v = (v,)
                args = {**c["args"], **dict(zip(names, v, strict=True))}
                new.append({"args": args, "marks": c["marks"] + vmarks})
        cases = new
    return cases


def _fixture(obj):
    """The function a ``@pytest.fixture`` holds and whether it is autouse,
    or ``None`` for anything else."""
    marker = getattr(obj, "_fixture_function_marker", None)  # pytest >= 8.4
    if marker is not None:
        return obj._get_wrapped_function(), marker
    marker = getattr(obj, "_pytestfixturefunction", None)  # older pytest
    if marker is not None:
        return getattr(obj, "__pytest_wrapped__", None).obj, marker
    return None


class ClassTest:
    """A test method of a pytest ``Test*`` class, run as pytest runs it: on
    a fresh instance, after the autouse fixtures, with the fixtures and
    (class or method) parametrized arguments its signature requests. A
    generator fixture is torn down after the test."""

    def __init__(self, module, cls, name):
        self.module, self.cls, self.name = module, cls, name
        method = inspect.getattr_static(cls, name)
        self.function = getattr(method, "__func__", method)
        self._slow = getattr(self.function, "_slow", False)
        # A mark applied over ``@staticmethod`` is on the staticmethod.
        self.pytestmark = [
            *getattr(cls, "pytestmark", []),
            *getattr(method, "pytestmark", getattr(self.function, "pytestmark", [])),
        ]

    def _fixtures(self, instance):
        """Fixture definitions by name: the module's, then the class's
        (which override them), bound to ``instance``."""
        found = {}
        for name, obj in vars(self.module).items():
            if (fixture := _fixture(obj)) is not None:
                found[getattr(fixture[1], "name", None) or name] = fixture
        for name in dir(self.cls):
            obj = inspect.getattr_static(self.cls, name, None)
            if _fixture(obj) is not None:
                fixture = _fixture(getattr(instance, name))
                found[getattr(fixture[1], "name", None) or name] = fixture
        return found

    def run_case(self, args: dict) -> None:
        instance = self.cls()
        fixtures = self._fixtures(instance)
        values = dict(args)
        teardown = []

        def call(function):
            kwargs = {p: resolve(p) for p in inspect.signature(function).parameters}
            result = function(**kwargs)
            if inspect.isgenerator(result):
                teardown.append(result)
                result = next(result)
            return result

        def resolve(name):
            if name not in values:
                if name not in fixtures:
                    raise LookupError(f"fixture '{name}' not found")
                values[name] = call(fixtures[name][0])
            return values[name]

        try:
            for name, (_, marker) in fixtures.items():
                if getattr(marker, "autouse", False):
                    resolve(name)
            call(getattr(instance, self.name))
        finally:
            for generator in reversed(teardown):
                for _ in generator:
                    pass

    def __call__(self, **args) -> None:
        self.run_case(args)


def _marked_skip(fn, sympy_pytest) -> None:
    """A class test's ``skip`` and true ``skipif`` marks skip it."""
    for mark in getattr(fn, "pytestmark", []):
        if mark.name == "skip" or (
            mark.name == "skipif" and mark.args and any(mark.args)
        ):
            raise sympy_pytest.Skipped(mark.kwargs.get("reason", mark.name))


def run_test(fn, sympy_pytest) -> None:
    """Run a test function, each of its parametrized cases for a
    ``@pytest.mark.parametrize``d one: it passes when every case that isn't
    skipped or expected to fail passes."""
    if isinstance(fn, ClassTest):
        _marked_skip(fn, sympy_pytest)
    cases = param_cases(fn)
    if cases is None:
        fn()
        return
    ran = False
    for case in cases:
        names = {m.name for m in case["marks"]}
        if names & {"skip", "skipif", "xfail"}:
            continue
        try:
            fn(**case["args"])
            ran = True
        except BaseException as e:
            # SymPy's `skip()` or pytest's own (`pytest.importorskip`).
            if isinstance(e, sympy_pytest.Skipped) or type(e).__name__ == "Skipped":
                continue
            raise
    if not ran:
        raise sympy_pytest.Skipped("all parametrized cases skipped")


def is_test_name(name: str) -> bool:
    """A test function's name: ``test_...`` or ``test<digit>...``."""
    return name.startswith("test_") or (name[4:5].isdigit() and name.startswith("test"))


def select_tests(module, only: list[str] | None):
    """Select callable tests in definition order; missing names are failures.
    A ``Test*`` class's methods are named ``Class::method``, as pytest's node
    ids name them."""
    available = {}
    for name, fn in vars(module).items():
        if is_test_name(name) and callable(fn):
            available[name] = fn
        elif (
            name.startswith("Test")
            and inspect.isclass(fn)
            and fn.__module__ == getattr(module, "__name__", None)
            and "__init__" not in vars(fn)
        ):
            # pytest's order: the class's own definitions, then its bases'.
            seen = set()
            for owner in fn.__mro__:
                for method in vars(owner):
                    if method in seen:
                        continue
                    seen.add(method)
                    if method.startswith("test") and callable(getattr(fn, method)):
                        available[f"{name}::{method}"] = ClassTest(module, fn, method)
    if only is None:
        return available, {}
    wanted = set(only)
    missing = {
        name: "fail: requested test not found or not callable"
        for name in sorted(wanted - available.keys())
    }
    return {name: fn for name, fn in available.items() if name in wanted}, missing


def fresh_test_state(engine="sympy_bela"):
    """A callable that returns bela to the current state's history-dependent
    parts: the caches and memos (``clear_cache``), the Dummy counter, and the
    random generators (seeded per test name, so random sample points, e.g.
    ``verify_numerically``'s, are the same on every run)."""
    import zlib

    if engine == "sympy":
        from sympy import Dummy
        from sympy.core.cache import clear_cache
        from sympy.core.random import seed
    else:
        from sympy_bela._random import seed
        from sympy_bela.sympy import Dummy
        from sympy_bela.sympy.core.cache import clear_cache

    count = Dummy._count

    def fresh(name: str) -> None:
        clear_cache()
        Dummy._count = count
        seed(zlib.crc32(name.encode()))

    return fresh


def hypothesis_profile() -> None:
    """SymPy's conftest profile (no deadline: a busy machine is slow), made
    deterministic for the guard: derandomized, without an example database.
    Like the deadline, the health check on slow input generation measures
    time, which the guard does not check: a loaded machine fails it."""
    import hypothesis

    hypothesis.settings.register_profile(
        "bela_suite",
        deadline=None,
        derandomize=True,
        database=None,
        suppress_health_check=[hypothesis.HealthCheck.too_slow],
    )
    hypothesis.settings.load_profile("bela_suite")


class TestTimeout(BaseException):
    """The per-test alarm. Not an ``Exception``: Hypothesis would take it
    for a failing example, replay it in time and report a ``FlakyFailure``,
    and code under test catching ``Exception`` would swallow it."""


def child(
    rel: str,
    skip: tuple = (),
    only: list[str] | None = None,
    *,
    engine: str = "sympy_bela",
    measure=None,
) -> None:
    import faulthandler
    import importlib.util
    import linecache
    import signal
    import traceback

    # The child is not run by pytest, so pyproject's faulthandler_timeout
    # does not apply: dump every thread's stack (to stderr, which the
    # parent reports) shortly before the parent kills a hung file.
    faulthandler.dump_traceback_later(FILE_TIMEOUT - 30, exit=False)

    import_started = time.perf_counter()
    import sympy
    import sympy.testing.pytest as sympy_pytest

    sympy_imported = time.perf_counter()

    importing = [False]  # True while the test module's top level runs

    bench = str(Path(__file__).resolve().parent)
    if bench not in sys.path:
        sys.path.insert(0, bench)
    from _sympy_redirect import install_redirect, native_external_test_source

    real_root = Path(sympy.__file__).parent
    bela_import_started = time.perf_counter()
    if engine == "sympy_bela":
        importlib.import_module(
            "sympy_bela.sympy"
        )  # otherwise first imported by install_redirect
    bela_imported = time.perf_counter()
    if engine == "sympy_bela":
        install_redirect(importing)
        accept_bela_deprecations(sympy_pytest)
    accept_raises_arguments(sympy_pytest)

    results = {}
    times: dict[str, float] = {}
    file = real_root / rel
    spec = importlib.util.spec_from_file_location("sympy_suite_test", file)
    mod = importlib.util.module_from_spec(spec)
    # Relative imports (`from .test_latex import ...`) resolve in the test
    # file's own SymPy package, through the redirect.
    mod.__package__ = ".".join(("sympy", *Path(rel).parent.parts))
    importing[0] = True
    module_started = time.perf_counter()
    executed_source = None
    executed_lines = None
    try:
        # Before the module runs: ``@given`` captures the settings in force
        # when it decorates (SymPy's conftest loads its profile first too).
        if "hypothesis" in sys.modules or "hypothesis" in file.read_text(
            encoding="utf-8"
        ):
            hypothesis_profile()
        # Keep guarded 1.14 tests intact, replacing only individually
        # reviewed master expectations for deliberate correctness fixes.
        sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "just"))
        from just.reference.sympy_adoptions import TEST_EDITS, test_source

        native_external = (
            native_external_test_source(rel, file.read_text(encoding="utf-8"))
            if engine == "sympy_bela"
            else None
        )
        if native_external is not None:
            # This is an AST with the installed source's original positions.
            exec(compile(native_external, str(file), "exec"), mod.__dict__)  # noqa: S102
        elif engine == "sympy_bela" and rel in TEST_EDITS:
            # The installed file with narrowly reviewed expectation edits.
            executed_source = test_source(rel, file.read_text(encoding="utf-8"))
            exec(compile(executed_source, str(file), "exec"), mod.__dict__)  # noqa: S102
        else:
            spec.loader.exec_module(mod)
        if engine == "sympy_bela":
            accept_bela_deprecation_class(mod, rel, sympy_pytest)
    except BaseException as e:  # noqa: BLE001
        results["<import>"] = f"error: {type(e).__name__}: {e}"[:200]
        print("RESULTS " + json.dumps(results))
        return
    finally:
        importing[0] = False
        print(
            "STARTUP "
            + json.dumps(
                {
                    "sympy_import_seconds": sympy_imported - import_started,
                    "bela_import_seconds": bela_imported - bela_import_started,
                    "shim_seconds": (bela_import_started - sympy_imported)
                    + (module_started - bela_imported),
                    "test_import_seconds": time.perf_counter() - module_started,
                }
            ),
            flush=True,
        )

    def alarm(*_):
        raise TestTimeout("timed out")

    use_alarm = hasattr(signal, "SIGALRM")
    if use_alarm:
        signal.signal(signal.SIGALRM, alarm)
    execute = run_test
    diagnostic = None
    if directory := os.environ.get("BELA_GUARD_PROFILE_DIR"):
        from _suite_profile import FileProfile

        diagnostic = FileProfile(
            directory,
            rel,
            run_test,
            python=os.environ.get("BELA_GUARD_PROFILE_MODE") == "python",
        )
        execute = diagnostic
    # Each test starts from the state the file's import left, whichever
    # tests ran before it in this child (the guard splits a slow file's
    # names across children by last run's times): SymPy's own results
    # depend on that history, e.g. Dummy names compare as strings, so
    # Dummy_999 sorts after Dummy_1000 and test_systems.py's integration
    # constants renumber differently when its counter crosses a power of
    # ten. ``fresh`` clears the caches and restores the Dummy counter.
    fresh = fresh_test_state(engine)
    # Keep definition order even when the caller supplies a different order.
    selected, missing = select_tests(mod, only)
    results.update(missing)
    focused_slow = set(json.loads(os.environ.get("SYMPY_SUITE_FOCUSED_SLOW", "[]")))
    for name, fn in selected.items():
        if name in skip:
            continue
        if getattr(mod, "disabled", False):  # SymPy's marker for missing deps
            results[name] = "skip"
            continue
        if (
            getattr(fn, "_slow", False)
            and os.environ.get("SYMPY_SUITE_SLOW") == "0"
            and f"{rel}::{name}" not in focused_slow
        ):
            # SymPy's @slow, skipped as its own runner does unless asked
            results[name] = "skip(slow)"
            continue
        fresh(name)
        print("START " + name, flush=True)
        if use_alarm:
            # SymPy's @slow tests take tens of seconds in SymPy itself
            limit = int(os.environ.get("SYMPY_SUITE_TIMEOUT") or TIMEOUT)
            signal.alarm(limit * (2 if getattr(fn, "_slow", False) else 1))
        started = time.perf_counter()
        try:
            if measure is None:
                execute(fn, sympy_pytest)
            else:
                measure(name, execute, fn, sympy_pytest)
            results[name] = "pass"
        except sympy_pytest.XFail:
            results[name] = "xfail"
        except sympy_pytest.Skipped:
            results[name] = "skip"
        except BaseException as e:
            if isinstance(e, KeyboardInterrupt):
                raise
            if type(e).__name__ == "Skipped":  # pytest's own skip
                results[name] = "skip"
            elif type(e).__name__ == "XPass":
                results[name] = "xpass"
            else:
                where = ""
                lineno = None
                filename = str(file)
                for frame, n in traceback.walk_tb(e.__traceback__):
                    if frame.f_code.co_filename == filename:
                        lineno = n
                frame = None  # do not retain the failed test's locals
                if lineno is not None:
                    # Use the line number and text from the same source.
                    if executed_source is None:
                        line = linecache.getline(filename, lineno)
                    else:
                        if executed_lines is None:
                            # read_text normalizes the line endings. Unicode
                            # paragraph separators inside strings aren't lines.
                            executed_lines = executed_source.split("\n")
                        line = executed_lines[lineno - 1]
                    where = f" [line {lineno}: {line.strip()}]"
                try:
                    msg = str(e)
                except Exception:  # noqa: BLE001
                    msg = repr(e)
                results[name] = f"fail: {type(e).__name__}: {msg}"[:200] + where[:200]
        finally:
            if use_alarm:
                signal.alarm(0)
            times[name] = time.perf_counter() - started
    if diagnostic is not None:
        diagnostic.finish()
    print("TIMES " + json.dumps(times))
    print("RESULTS " + json.dumps(results))


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("files", nargs="*", help="paths relative to the sympy package")
    ap.add_argument("--all", action="store_true", help="run every SymPy test file")
    ap.add_argument(
        "--startup",
        choices=("auto", "subprocess", "forkserver"),
        help="guard process startup (default: auto or BELA_SUITE_STARTUP)",
    )
    ap.add_argument(
        "--only",
        nargs="*",
        default=None,
        help="run only these test function names (one file; preserves definition order)",
    )
    ap.add_argument("--child", help=argparse.SUPPRESS)
    ap.add_argument("--only-from", help=argparse.SUPPRESS)
    ap.add_argument("--skip", action="append", default=[], help=argparse.SUPPRESS)
    ap.add_argument("--list-passing", action="store_true", help="print passing tests")
    ap.add_argument("--failures", action="store_true", help="print failure messages")
    args = ap.parse_args()
    if args.only_from:
        args.only = json.loads(Path(args.only_from).read_text(encoding="utf-8"))
    if args.child:
        child(args.child, tuple(args.skip), args.only)
        return
    files = args.files or (all_test_files() if args.all else [])
    if not files:
        ap.error("give test files or --all")
    if args.only is not None and len(files) != 1:
        ap.error("--only requires exactly one test file")
    selection = {files[0]: args.only} if args.only is not None else None
    totals = {"pass": 0, "fail": 0, "other": 0}
    for f, res in run_files(files, selected=selection, startup=args.startup).items():
        passed = [t for t, r in res.items() if r == "pass"]
        failed = {
            t: r for t, r in res.items() if r != "pass" and r not in ("xfail", "skip")
        }
        totals["pass"] += len(passed)
        totals["fail"] += len(failed)
        totals["other"] += len(res) - len(passed) - len(failed)
        if args.list_passing:
            for t in passed:
                print(f"{f}::{t}")
            continue
        print(f"{f}: {len(passed)} passed, {len(failed)} failed")
        if args.failures:
            for t, r in failed.items():
                print(f"    {t}: {r}")
    if not args.list_passing:
        print(
            f"total: {totals['pass']} passed, {totals['fail']} failed, "
            f"{totals['other']} xfail/skip"
        )
    if args.only is not None and totals["fail"]:
        sys.exit(1)


if __name__ == "__main__":
    main()
