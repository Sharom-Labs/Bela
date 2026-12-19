"""Child process of just/reference/sympy_drift.py: run inputs under one SymPy version.

Runs with a throwaway venv's interpreter (one SymPy version installed, no
bela). Every mode reads a JSON job file ``{"items": [...], ...}`` and
appends one JSON line per finished item to ``--out``, flushed as it goes, so
the driver can resume after a crash or hang (items already in ``--out`` are
skipped; a ``start`` line names the item in flight).

    python _sympy_drift_child.py tests JOB OUT      # SymPy test functions
    python _sympy_drift_child.py doc-extract JOB OUT  # docstring examples
    python _sympy_drift_child.py doc-run JOB OUT    # replay docstring examples
    python _sympy_drift_child.py fuzz JOB OUT       # differential-fuzz cases
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import contextlib
import json
import os

# No plot windows: the macOS default backend opens them.
os.environ["MPLBACKEND"] = "Agg"
import signal
import time
import traceback
import warnings
import zlib

from just.runtime.portable import alarm

HERE = Path(__file__).resolve().parents[2] / "just"


class Timeout(BaseException):
    """The per-item alarm; not an Exception, so code under test can't swallow it."""


def _alarm(*_):
    raise Timeout("timed out")


def arm(seconds: float) -> None:
    # setitimer where it exists, else a watchdog thread (Windows)
    alarm(seconds, Timeout)


def disarm() -> None:
    alarm(0)


def message(e: BaseException) -> str:
    try:
        text = str(e)
    except Exception:  # noqa: BLE001
        text = repr(e)
    return text[:400]


def fresh(name: str, dummy_count: int) -> None:
    """Caches cleared, Dummy counter and random generators reset (per item)."""
    import random

    from sympy import Dummy
    from sympy.core.cache import clear_cache

    clear_cache()
    Dummy._count = dummy_count
    seed = zlib.crc32(name.encode())
    random.seed(seed)
    try:
        from sympy.core import random as sympy_random

        sympy_random.seed(seed)
    except Exception:  # noqa: BLE001, S110
        pass


# -- SymPy test functions ---------------------------------------------------


def param_cases(fn):
    marks = [m for m in getattr(fn, "pytestmark", []) if m.name == "parametrize"]
    if not marks:
        return None
    cases = [{"args": {}, "marks": ()}]
    for m in marks:
        names, values = m.args[0], m.args[1]
        if isinstance(names, str):
            names = [n.strip() for n in names.split(",") if n.strip()]
        new = []
        for c in cases:
            for v in values:
                vmarks = ()
                if hasattr(v, "values") and hasattr(v, "marks"):
                    vmarks, v = tuple(v.marks), v.values
                elif len(names) == 1:
                    v = (v,)
                new.append(
                    {
                        "args": {**c["args"], **dict(zip(names, v))},
                        "marks": c["marks"] + vmarks,
                    }
                )
        cases = new
    return cases


def call_test(fn, skipped_type) -> None:
    cases = param_cases(fn)
    if cases is None:
        fn()
        return
    ran = False
    for case in cases:
        if {m.name for m in case["marks"]} & {"skip", "skipif", "xfail"}:
            continue
        try:
            fn(**case["args"])
            ran = True
        except BaseException as e:
            if isinstance(e, skipped_type) or type(e).__name__ == "Skipped":
                continue
            raise
    if not ran:
        raise skipped_type("all parametrized cases skipped")


def hypothesis_profile() -> None:
    try:
        import hypothesis
    except ImportError:
        return
    hypothesis.settings.register_profile(
        "drift",
        deadline=None,
        derandomize=True,
        database=None,
        suppress_health_check=[hypothesis.HealthCheck.too_slow],
    )
    hypothesis.settings.load_profile("drift")


class MissingInThisVersion(Exception):
    pass


def _stub(qualname):
    class Stub:
        """Stands in for a SymPy name this version does not have."""

        def __init__(self, *a, **k):
            raise MissingInThisVersion(qualname)

        def __class_getitem__(cls, item):
            return cls

        def __init_subclass__(cls, **k):
            pass

    Stub.__name__ = Stub.__qualname__ = qualname.rsplit(".", 1)[-1]
    return Stub


class _StubModule(type(sys)):
    def __getattr__(self, name):
        if name.startswith("__"):
            raise AttributeError(name)
        return _stub(f"{self.__name__}.{name}")


@contextlib.contextmanager
def stub_missing_sympy_names(record: list):
    """While a test module imports: missing ``sympy.*`` modules and names
    imported from them become stubs (recorded in ``record``)."""
    import builtins
    import importlib

    real = builtins.__import__

    def hook(name, globals=None, locals=None, fromlist=(), level=0):
        target = name
        if level and globals and globals.get("__package__"):
            target = importlib.util.resolve_name(
                "." * level + name, globals["__package__"]
            )
        if target.partition(".")[0] != "sympy":
            return real(name, globals, locals, fromlist, level)
        try:
            module = real(name, globals, locals, fromlist, level)
        except ModuleNotFoundError:
            parts = target.split(".")
            for i in range(1, len(parts) + 1):
                sub = ".".join(parts[:i])
                if sub not in sys.modules:
                    try:
                        importlib.import_module(sub)
                    except ImportError:
                        sys.modules[sub] = _StubModule(sub)
                        record.append(sub)
            module = sys.modules[target] if fromlist else sys.modules[parts[0]]
        for attr in fromlist or ():
            if attr != "*" and not hasattr(module, attr):
                try:
                    importlib.import_module(f"{module.__name__}.{attr}")
                except ImportError:
                    setattr(module, attr, _stub(f"{module.__name__}.{attr}"))
                    record.append(f"{module.__name__}.{attr}")
        return module

    builtins.__import__ = hook
    try:
        yield
    finally:
        builtins.__import__ = real


def run_tests(job, done, emit) -> None:
    """``job``: ``files`` (each a ``root`` directory holding ``sympy/``'s
    test files, a ``file`` relative to it and the test ``names``) and
    ``timeout``. Records are keyed ``file::name``."""
    for f in job["files"]:
        if all(f"{f['file']}::{n}" in done for n in f["names"]):
            continue
        run_file(f["root"], f["file"], f["names"], job["timeout"], done, emit)


def run_file(root, rel_file, names, timeout, done, emit) -> None:
    import importlib.util

    import sympy
    import sympy.testing.pytest as sp

    file = Path(root) / rel_file
    rel = Path(rel_file)
    spec = importlib.util.spec_from_file_location("sympy_drift_test", file)
    mod = importlib.util.module_from_spec(spec)
    # Relative imports resolve in the installed library's own test package.
    mod.__package__ = ".".join(("sympy", *rel.parent.parts))
    if "hypothesis" in file.read_text(encoding="utf-8"):
        hypothesis_profile()
    stubbed: list[str] = []
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            try:
                spec.loader.exec_module(mod)
            except ImportError:
                # A test file of the other version importing SymPy names
                # this one lacks: stand them in so the file's other tests
                # still run (a test using one fails with MissingInThisVersion).
                mod = importlib.util.module_from_spec(spec)
                mod.__package__ = ".".join(("sympy", *rel.parent.parts))
                with stub_missing_sympy_names(stubbed):
                    spec.loader.exec_module(mod)
    except BaseException as e:  # noqa: BLE001
        for name in names:
            if f"{rel_file}::{name}" not in done:
                emit(
                    id=f"{rel_file}::{name}",
                    status="import-error",
                    exc=type(e).__name__,
                    msg=message(e),
                )
        return
    signal.signal(signal.SIGALRM, _alarm) if hasattr(signal, "SIGALRM") else None
    count = sympy.Dummy._count
    deprecation = getattr(
        __import__("sympy.utilities.exceptions", fromlist=["x"]),
        "SymPyDeprecationWarning",
        DeprecationWarning,
    )
    for name in names:
        tid = f"{rel_file}::{name}"
        if tid in done:
            continue
        fn = getattr(mod, name, None)
        if not callable(fn):
            emit(id=tid, status="missing")
            continue
        if getattr(mod, "disabled", False):
            emit(id=tid, status="skip")
            continue
        fresh(name, count)
        emit(start=tid)
        status, exc, msg, where = "pass", None, None, None
        started = time.perf_counter()
        with warnings.catch_warnings(record=True) as caught:
            warnings.simplefilter("always")
            try:
                arm(timeout * (2 if getattr(fn, "_slow", False) else 1))
                call_test(fn, sp.Skipped)
            except sp.XFail:
                status = "xfail"
            except sp.Skipped:
                status = "skip"
            except Timeout:
                status = "timeout"
            except BaseException as e:
                if isinstance(e, KeyboardInterrupt):
                    raise
                kind = type(e).__name__
                if kind == "Skipped":
                    status = "skip"
                elif kind == "XPass":
                    status = "xpass"
                else:
                    status = "fail" if isinstance(e, AssertionError) else "error"
                    exc, msg = kind, message(e)
                    for fr in traceback.extract_tb(e.__traceback__):
                        if fr.filename == str(file):
                            where = f"{fr.lineno}: {fr.line}"
            finally:
                disarm()
        deps = sorted(
            {
                str(w.message).splitlines()[0][:200]
                for w in caught
                if issubclass(w.category, (deprecation, DeprecationWarning))
                and "sympy" in (w.filename or "") + str(w.message).lower()
            }
        )
        if exc == "MissingInThisVersion":
            status = "needs-missing-api"
        emit(
            id=tid,
            stubbed=stubbed[:5] or None,
            status=status,
            exc=exc,
            msg=msg,
            where=where,
            deprecations=deps[:5],
            t=round(time.perf_counter() - started, 3),
        )


# -- docstring examples -------------------------------------------------------


def doc_extract(job, done, emit) -> None:
    """Each wanted docstring's examples, found as SymPy's runtests finds them."""
    import doctest as pdoctest
    import importlib

    from sympy.testing import runtests as rt

    wanted = job["names"]
    by_module: dict[str, list[str]] = {}
    for name in wanted:
        if name in done:
            continue
        parts = name.split(".")
        for i in range(len(parts), 0, -1):
            mod = ".".join(parts[:i])
            try:
                with warnings.catch_warnings():
                    warnings.simplefilter("ignore")
                    importlib.import_module(mod)
            except BaseException:  # noqa: BLE001, S112
                continue
            by_module.setdefault(mod, []).append(name)
            break
        else:
            emit(id=name, missing=True)
    for mod, names in by_module.items():
        try:
            with warnings.catch_warnings():
                warnings.simplefilter("ignore")
                tests = rt.SymPyDocTestFinder().find(pdoctest._normalize_module(mod))
        except BaseException as e:  # noqa: BLE001
            for name in names:
                emit(id=name, missing=True, error=message(e))
            continue
        found = {t.name: t for t in tests}
        for name in names:
            t = found.get(name)
            if t is None:
                emit(id=name, missing=True)
                continue
            emit(
                id=name,
                examples=[
                    {
                        "source": e.source,
                        "want": e.want,
                        "exc_msg": e.exc_msg,
                        "options": {
                            n: e.options[f]
                            for n, f in pdoctest.OPTIONFLAGS_BY_NAME.items()
                            if f in e.options
                        },
                    }
                    for e in t.examples
                ],
                depends=t.globs.get("_doctest_depends_on") or None,
            )


def doc_run(job, done, emit) -> None:
    """Replay each docstring's examples (from either version's text) with
    SymPy's own doctest runner and checker, recording every example's
    actual output."""
    import doctest as pdoctest
    from io import StringIO

    import sympy.external.importtools as it
    from sympy.testing import runtests as rt

    it.WARN_OLD_VERSION = False
    it.WARN_NOT_INSTALLED = False
    try:
        from sympy.plotting.plot import unset_show

        unset_show()
    except Exception:  # noqa: BLE001, S110
        pass
    signal.signal(signal.SIGALRM, _alarm) if hasattr(signal, "SIGALRM") else None
    flags = {n: getattr(pdoctest, n) for n in pdoctest.OPTIONFLAGS_BY_NAME}
    count = __import__("sympy").Dummy._count
    for item in job["items"]:
        name = item["id"]
        if name in done:
            continue
        depends = item.get("depends")
        if depends:
            try:
                rt.SymPyDocTests._check_dependencies(None, **depends)
            except Exception as e:  # noqa: BLE001
                emit(id=name, skipped=message(e))
                continue
        examples = []
        for e in item["examples"]:
            ex = pdoctest.Example(e["source"], e["want"], e["exc_msg"])
            ex.options = {flags[k]: v for k, v in e["options"].items() if k in flags}
            examples.append(ex)
        test = pdoctest.DocTest(examples, {}, name, None, 0, None)
        record: list = [None] * len(examples)

        class Recorder(rt.SymPyDocTestRunner):
            def _put(self, example, outcome, got, examples=examples, record=record):
                i = next(i for i, x in enumerate(examples) if x is example)
                record[i] = [outcome, got[-3000:]]

            def report_start(self, out, test, example):
                arm(job["timeout"])

            def report_success(self, out, test, example, got):
                disarm()
                self._put(example, "pass", got)

            def report_failure(self, out, test, example, got):
                disarm()
                self._put(example, "fail", got)

            def report_unexpected_exception(self, out, test, example, exc_info):
                disarm()
                kind = "timeout" if exc_info[0] is Timeout else "error"
                text = "".join(traceback.format_exception_only(*exc_info[:2])).strip()
                self._put(example, kind, text[-1500:])

        runner = Recorder(
            optionflags=pdoctest.ELLIPSIS
            | pdoctest.NORMALIZE_WHITESPACE
            | pdoctest.IGNORE_EXCEPTION_DETAIL
        )
        runner._checker = rt.SymPyOutputChecker()
        fresh(name, count)
        emit(start=name)
        old_stdout, buf = sys.stdout, StringIO()
        sys.stdout = buf
        old_hook = sys.displayhook
        state = rt.setup_pprint()
        try:
            with warnings.catch_warnings():
                warnings.simplefilter("ignore")
                runner.run(test, out=buf.write, clear_globs=False)
        except Timeout:
            pass
        finally:
            disarm()
            sys.stdout = old_stdout
            sys.displayhook = old_hook
            try:
                import sympy.interactive.printing as ip
                from sympy.printing.pretty import stringpict
                from sympy.printing.pretty.pretty import pprint_use_unicode

                ip.NO_GLOBAL = False
                pprint_use_unicode(state[0])
                stringpict._GLOBAL_WRAP_LINE = state[1]
            except Exception:  # noqa: BLE001, S110
                pass
        emit(id=name, results=record)


# -- differential-fuzz cases --------------------------------------------------


def fuzz(job, done, emit) -> None:
    """SymPy's outcome for each fuzz case, as just/fuzzing/_fuzz_ops.py computes it,
    with the exception message as well as its type."""
    sys.path.insert(0, str(HERE))
    import sympy

    from just.fuzzing._fuzz_allow import normalize
    from just.fuzzing._fuzz_gen import build
    from just.fuzzing._fuzz_mods_ops import MOD_OPS
    from just.fuzzing._fuzz_mods_ops import apply as apply_mod
    from just.fuzzing._fuzz_ops import apply, text

    signal.signal(signal.SIGALRM, _alarm) if hasattr(signal, "SIGALRM") else None
    count = sympy.Dummy._count
    for item in job["items"]:
        cid, c = item["id"], item["case"]
        if cid in done:
            continue
        fresh(cid, count)
        emit(start=cid)
        started = time.perf_counter()
        try:
            arm(job["timeout"])
            with warnings.catch_warnings():
                warnings.simplefilter("ignore")
                e = build(c["desc"], sympy)
                if c["op"] in MOD_OPS:
                    v = apply_mod(c, e, sympy)
                else:
                    v = apply(c["op"], e, c["arg"], sympy)
                out = ["ok", normalize(text(v, sympy))]
        except Timeout:
            out = ["timeout"]
        except BaseException as exc:
            if isinstance(exc, KeyboardInterrupt):
                raise
            out = ["err", type(exc).__name__, message(exc)]
        finally:
            disarm()
        emit(id=cid, out=out, t=round(time.perf_counter() - started, 3))


def same_value(job, done, emit) -> None:
    """For each pair of ``srepr`` texts: do they rebuild equal objects?
    (Telling a printing-only change, such as argument order, from a value
    change.)"""
    import sympy

    ns = {k: getattr(sympy, k) for k in dir(sympy) if not k.startswith("_")}
    signal.signal(signal.SIGALRM, _alarm) if hasattr(signal, "SIGALRM") else None
    for item in job["items"]:
        if item["id"] in done:
            continue
        emit(start=item["id"])
        try:
            arm(job["timeout"])
            with warnings.catch_warnings():
                warnings.simplefilter("ignore")
                a, b = (eval(t, dict(ns)) for t in (item["a"], item["b"]))
                same = bool(a == b)
                if (
                    not same
                    and isinstance(a, (list, tuple))
                    and isinstance(b, (list, tuple))
                ):
                    same = sorted(map(str, a)) == sorted(map(str, b))
        except BaseException as e:
            if isinstance(e, KeyboardInterrupt):
                raise
            same = None
        finally:
            disarm()
        emit(id=item["id"], same=same)


def main() -> None:
    mode, job_path, out_path = sys.argv[1:4]
    job = json.loads(Path(job_path).read_text(encoding="utf-8"))
    done = set()
    out = Path(out_path)
    if out.exists():
        for line in out.read_text(encoding="utf-8").splitlines():
            try:
                rec = json.loads(line)
            except ValueError:
                continue
            if "id" in rec:
                done.add(rec["id"])
    sys.setrecursionlimit(max(sys.getrecursionlimit(), 1000))
    with open(out, "a", encoding="utf-8") as fh:

        def emit(**rec):
            fh.write(json.dumps(rec) + "\n")
            fh.flush()

        {
            "tests": run_tests,
            "doc-extract": doc_extract,
            "doc-run": doc_run,
            "fuzz": fuzz,
            "same-value": same_value,
        }[mode](job, done, emit)


if __name__ == "__main__":
    main()
