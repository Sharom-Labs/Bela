"""Child process of just/reference/sympy_doctests.py: SymPy modules' doctests.

Runs in the project environment (real SymPy and bela installed). The
docstrings are collected from the real SymPy module exactly as
``sympy.testing.runtests.SymPyDocTests.test_file`` does; with ``--mode
sympy_bela`` the ``sympy.*`` imports are then redirected to bela (the shared
bench/_sympy_redirect.py) before any example runs.

    python just/reference/_sympy_doctest_child.py --list
    python just/reference/_sympy_doctest_child.py --module sympy.core.add --mode sympy_bela --out F
    python just/reference/_sympy_doctest_child.py --module A --out FA --module B --out FB

Progress goes to the ``--out`` file as JSON lines, flushed as it happens so
the parent can recover after a hang or crash: ``start`` (a docstring
begins), ``example`` (one outcome), ``end`` (docstring done), ``skip``
(docstring skipped as runtests would), ``module`` (import failure) and
``done`` (module finished). A docstring already ended or marked ``hung`` in
the file is not rerun. Several modules run in one process (as SymPy's
``bin/doctest`` runs them) after all their docstrings are collected.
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
import signal
import traceback
import warnings

ROOT = Path(__file__).resolve().parents[2]


class ExampleTimeout(BaseException):
    """Raised by SIGALRM inside an example (BaseException: SymPy's own
    ``except Exception`` handlers must not swallow it)."""


def list_modules() -> None:
    """Print the dotted names of the modules runtests would doctest."""
    from sympy.testing import runtests as rt

    finder = rt.SymPyDocTests(rt.PyTestReporter(colors=False), False)
    blacklist = rt._get_doctest_blacklist()
    files = [
        f for f in finder.get_test_files("sympy") if not any(b in f for b in blacklist)
    ]
    root = finder._root_dir
    for f in sorted(files):
        rel = f[len(root) + 1 :]
        print(
            json.dumps(
                {
                    "module": rel.replace(os.sep, ".")[:-3],
                    "file": f,
                    "size": os.path.getsize(f),
                }
            )
        )


def setup_bela_pprint():
    """``runtests.setup_pprint`` against bela's own printing modules (a
    shim module would only take the attribute assignments itself)."""
    import sympy_bela.sympy.interactive.printing as interactive_printing
    from sympy_bela.sympy.printing.pretty import stringpict
    from sympy_bela.sympy.printing.pretty.pretty import pprint_use_unicode

    interactive_printing.NO_GLOBAL = True
    use_unicode_prev = pprint_use_unicode(False)
    wrap_line_prev = stringpict._GLOBAL_WRAP_LINE
    stringpict._GLOBAL_WRAP_LINE = False
    interactive_printing.init_printing(pretty_print=False)
    return use_unicode_prev, wrap_line_prev


def restore_pprint(prefix, use_unicode_prev, wrap_line_prev) -> None:
    import importlib

    importlib.import_module(prefix + ".interactive.printing").NO_GLOBAL = False
    importlib.import_module(prefix + ".printing.pretty.pretty").pprint_use_unicode(
        use_unicode_prev
    )
    importlib.import_module(
        prefix + ".printing.pretty.stringpict"
    )._GLOBAL_WRAP_LINE = wrap_line_prev


def describe(exc_info) -> str:
    try:
        text = "".join(traceback.format_exception_only(*exc_info[:2])).strip()
    except Exception:  # noqa: BLE001
        text = exc_info[0].__name__
    return text[-2000:]


def open_out(out_path: str):
    """The docstrings already finished in ``out_path`` and an ``emit``
    appending records to it."""
    done = set()
    try:
        for line in Path(out_path).read_text(encoding="utf-8").splitlines():
            rec = json.loads(line)
            if rec["type"] in ("end", "skip", "hung"):
                done.add(rec["name"])
    except FileNotFoundError:
        pass
    out = open(out_path, "a", encoding="utf-8", buffering=1)  # noqa: SIM115

    def emit(**rec):
        out.write(json.dumps(rec) + "\n")
        out.flush()

    return done, emit, out


def collect(name: str, out_path: str):
    """``(emit, out, tests)``: the docstrings of real SymPy's module
    ``name`` still to run (None after an import failure), collected as
    ``SymPyDocTests.test_file`` does, before any redirection."""
    import doctest as pdoctest

    from sympy.testing import runtests as rt

    done, emit, out = open_out(out_path)
    try:
        module = pdoctest._normalize_module(name)
        tests = rt.SymPyDocTestFinder().find(module)
    except BaseException as e:  # noqa: BLE001
        emit(type="module", error=describe((type(e), e)))
        return emit, out, None
    tests = [t for t in tests if len(t.examples) > 0]
    tests.sort(key=lambda t: -t.lineno)

    # Dependencies are checked against the real environment, before the
    # redirection (runtests checks them per docstring, just before it runs).
    runnable = []
    for test in tests:
        if test.name in done:
            continue
        depends = test.globs.get("_doctest_depends_on")
        if depends:
            try:
                rt.SymPyDocTests._check_dependencies(None, **depends)
            except rt.DependencyError as e:
                emit(
                    type="skip",
                    name=test.name,
                    lineno=test.lineno,
                    examples=len(test.examples),
                    reason=str(e),
                )
                continue
        runnable.append(test)
    return emit, out, runnable


def run_modules(
    names: list[str], mode: str, out_paths: list[str], timeout: int, prepare=None
) -> None:
    """Run the doctests of each module in ``names``, recording to the
    matching ``out_paths``; the redirection is installed once, after every
    module's docstrings are collected. A module's file ends with a
    ``done`` record. ``prepare``, if given, is called just before the
    examples run (just/reference/sympy_determinism.py varies the process state
    there)."""

    import sympy.external.importtools
    from sympy.testing import runtests as rt

    # As runtests._doctest: no optional-dependency warnings, no plot windows.
    sympy.external.importtools.WARN_OLD_VERSION = False
    sympy.external.importtools.WARN_NOT_INSTALLED = False
    from sympy.plotting.plot import unset_show

    unset_show()
    if mode == "sympy_bela":
        # The redirect is installed later, so bela's plotting needs the same.
        from sympy_bela.sympy.plotting.plot import unset_show as bela_unset_show

        bela_unset_show()
    rt.clear_cache()
    collected = [collect(name, path) for name, path in zip(names, out_paths)]

    prefix = "sympy"
    setup = rt.setup_pprint
    if mode == "sympy_bela":
        bench = str(ROOT / "bench")
        if bench not in sys.path:
            sys.path.insert(0, bench)
        from _sympy_redirect import install_redirect

        install_redirect([False])
        prefix, setup = "sympy_bela.sympy", setup_bela_pprint

    use_alarm = hasattr(signal, "SIGALRM")

    def alarm(*_):
        raise ExampleTimeout(f"example timed out after {timeout}s")

    if use_alarm:
        signal.signal(signal.SIGALRM, alarm)
    if prepare is not None:
        prepare()

    for emit, out, runnable in collected:
        if runnable is not None:
            if len(collected) > 1:
                rt.clear_cache()  # as runtests does for each file
            run_tests(runnable, emit, prefix, setup, timeout, use_alarm)
        emit(type="done")
        out.close()


def run_tests(runnable, emit, prefix, setup, timeout, use_alarm) -> None:
    import doctest as pdoctest
    from io import StringIO

    from sympy.testing import runtests as rt

    class Recorder(rt.SymPyDocTestRunner):
        """SymPy's runner, recording each example's outcome."""

        def _record(self, test, example, outcome, **detail):
            if use_alarm:
                signal.alarm(0)
            emit(
                type="example",
                name=test.name,
                index=next(i for i, e in enumerate(test.examples) if e is example),
                outcome=outcome,
                **detail,
            )

        def report_start(self, out, test, example):
            if use_alarm:
                signal.alarm(timeout)

        def report_success(self, out, test, example, got):
            self._record(test, example, "pass")

        def report_failure(self, out, test, example, got):
            self._record(test, example, "fail", got=got[-4000:])

        def report_unexpected_exception(self, out, test, example, exc_info):
            outcome = "timeout" if exc_info[0] is ExampleTimeout else "error"
            self._record(test, example, outcome, got=describe(exc_info))

    for test in runnable:
        if prefix == "sympy_bela.sympy":
            from just.reference.sympy_adoptions import doctest_expectations

            doctest_expectations(test)
        examples = [
            {
                "lineno": test.lineno + e.lineno + 1,
                "source": e.source[-2000:],
                "want": (e.want if e.exc_msg is None else e.exc_msg)[-4000:],
                "raises": e.exc_msg is not None,
                "skip": bool(e.options.get(pdoctest.SKIP)),
            }
            for e in test.examples
        ]
        emit(type="start", name=test.name, lineno=test.lineno, examples=examples)
        runner = Recorder(
            optionflags=pdoctest.ELLIPSIS
            | pdoctest.NORMALIZE_WHITESPACE
            | pdoctest.IGNORE_EXCEPTION_DETAIL
        )
        runner._checker = rt.SymPyOutputChecker()
        test.globs = {}  # runtests' default (non-"normal") mode
        old_stdout, new = sys.stdout, StringIO()
        sys.stdout = new
        old_displayhook = sys.displayhook
        use_unicode_prev, wrap_line_prev = setup()
        try:
            with warnings.catch_warnings():
                # runtests turns sympy.* DeprecationWarnings into errors; the
                # same for bela's modules standing in for them.
                warnings.filterwarnings(
                    "error", ".*", DeprecationWarning, module="sympy_bela.*"
                )
                failed, _ = runner.run(test, out=new.write, clear_globs=False)
        except ExampleTimeout:
            failed = 1  # fired outside an example (between them)
        finally:
            if use_alarm:
                signal.alarm(0)
            sys.stdout = old_stdout
        if not failed:
            sys.displayhook = old_displayhook
            restore_pprint(prefix, use_unicode_prev, wrap_line_prev)
        emit(type="end", name=test.name)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--list", action="store_true")
    ap.add_argument("--module", action="append", default=[])
    ap.add_argument("--mode", choices=("sympy_bela", "reference"), default="sympy_bela")
    ap.add_argument("--out", action="append", default=[])
    ap.add_argument("--timeout", type=int, default=30)
    args = ap.parse_args()
    if args.list:
        list_modules()
    else:
        warnings.filterwarnings("ignore", category=SyntaxWarning)
        if len(args.module) != len(args.out):
            ap.error("give one --out per --module")
        run_modules(args.module, args.mode, args.out, args.timeout)


if __name__ == "__main__":
    main()
