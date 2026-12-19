# /// script
# requires-python = ">=3.12"
# ///
"""Parity between the two adapters of the shared native API: the Python
default path and the same operation run as the C adapter runs it
(``_native_call_as_c``: the arguments as C values, the native host) must
give byte-identical results.

    uv run just/coverage/print_parity.py                # printing over the corpus
    uv run just/coverage/print_parity.py --write-known  # record the remaining differences
    uv run just/coverage/print_parity.py --harvest      # rebuild the corpus

Printing: each printing function (``latex(e)``, ``sstr(e)``, the code
printers, ...) over the corpus (``tests/py/printing/print_parity_corpus.txt``,
one ``srepr`` per line: every SymPy value SymPy 1.14's docstring examples
produce when run on bela). Every operation's verifier cases run both
ways in ``just/native/native_parity.py``. The differences that remain are listed in
``tests/py/printing/print_parity_known.txt`` (a burn-down list: fix one,
remove its line); ``tests/py/printing/test_print_parity.py`` fails on any
other difference.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import contextlib
import doctest
import importlib
import io
import os
import pkgutil

from just.runtime.portable import alarm

ROOT = Path(__file__).resolve().parents[2]
CORPUS = ROOT / "tests" / "py" / "printing" / "print_parity_corpus.txt"
KNOWN = ROOT / "tests" / "py" / "printing" / "print_parity_known.txt"

#: The printing operations compared, with the settings bags tried.
FUNCTIONS = [
    ("sstr", {}),
    ("sstr", {"order": "old"}),
    ("sstrrepr", {}),
    ("srepr", {}),
    ("latex", {}),
    ("latex", {"mode": "inline"}),
    ("pretty", {}),
    ("pretty", {"use_unicode": False}),
    ("mathml", {}),
    ("ccode", {}),
    ("fcode", {}),
    ("pycode", {}),
    ("octave_code", {}),
    ("julia_code", {}),
    ("rust_code", {}),
    ("jscode", {}),
    ("rcode", {}),
    ("mathematica_code", {}),
    ("maple_code", {}),
    ("glsl_code", {}),
    ("cxxcode", {}),
]

#: Python containers and scalars as the printed object (the printers'
#: `_print_list`, `_print_dict`, `emptyPrinter`, ...), as Python source.
PYTHON_VALUES = [
    "[x, y]",
    "(x,)",
    "(x, y**2)",
    "{x: 1, y: x/2}",
    "{x, y}",
    "set()",
    "[]",
    "()",
    "{}",
    "None",
    "3",
    "2.5",
    "1e-7",
    "1e16",
    "True",
    "'abc'",
    "[[x], (y, 1)]",
    "[S(1)/2, x**2]",
    "[None, 'a', 1.5, False]",
    "{1: x, 2: [y]}",
    "[x, 3]",
    "[True]",
    "(x, (y,))",
]

# Modules whose examples need optional software, draw, or never finish.
SKIP_MODULES = ("sympy.plotting", "sympy.interactive", "sympy.testing", "sympy.this")


class _Timeout(Exception):
    pass


def _values(v, out: list, depth: int = 0) -> None:
    """The SymPy objects in a result (containers opened)."""
    from sympy_bela.sympy.core.basic import Basic

    if depth > 3:
        return
    if isinstance(v, Basic):
        out.append(v)
    elif isinstance(v, (list, tuple, set, frozenset)):
        for x in list(v)[:20]:
            _values(x, out, depth + 1)
    elif isinstance(v, dict):
        for k, x in list(v.items())[:20]:
            _values(k, out, depth + 1)
            _values(x, out, depth + 1)


def harvest() -> list[str]:
    os.environ["MPLBACKEND"] = "Agg"  # examples that plot must not open windows
    import sympy
    import sympy_bela.sympy as sympy_bela
    from sympy_bela.sympy import srepr, sympify

    seen: dict[str, None] = {}
    parser = doctest.DocTestParser()
    finder = doctest.DocTestFinder(exclude_empty=True)
    names = [m.name for m in pkgutil.walk_packages(sympy.__path__, "sympy.")]
    for name in sorted(names):
        if name.startswith(SKIP_MODULES) or ".tests" in name:
            continue
        try:
            with (
                contextlib.redirect_stdout(io.StringIO()),
                contextlib.redirect_stderr(io.StringIO()),
            ):
                mod = importlib.import_module(name)
                tests = finder.find(mod)
        except BaseException:  # noqa: BLE001,S112 - optional dependencies
            continue
        for t in tests:
            ns: dict = {}
            for ex in parser.get_examples(t.docstring or ""):
                src = ex.source.replace("sympy", "sympy_bela.sympy")
                out: list = []
                alarm(2, _Timeout)
                try:
                    with (
                        contextlib.redirect_stdout(io.StringIO()),
                        contextlib.redirect_stderr(io.StringIO()),
                    ):
                        try:
                            code = compile(src, "<doctest>", "eval")
                            _values(eval(code, ns), out)
                        except SyntaxError:
                            exec(compile(src, "<doctest>", "exec"), ns)  # noqa: S102
                except BaseException:  # noqa: BLE001,S110 - examples may fail on bela
                    pass
                finally:
                    alarm(0)
                for v in out:
                    try:
                        s = srepr(v)
                        if "\n" in s or len(s) > 2000 or s in seen:
                            continue
                        alarm(2, _Timeout)
                        try:
                            ok = srepr(sympify(s)) == s  # round-trips
                        finally:
                            alarm(0)
                        if ok:
                            seen[s] = None
                    except BaseException:  # noqa: BLE001,S112
                        continue
    del sympy_bela
    return list(seen)


def corpus() -> list[str]:
    return [ln for ln in CORPUS.read_text(encoding="utf-8").splitlines() if ln]


def outcome(f, *args, **kwargs) -> str:
    """``ok:<str(result)>`` or ``err:<class>: <str(exc)>``; for the C side
    (``_native_call_as_c``) the class and message C reports."""
    from sympy_bela._sympy_bela import NativeCallError

    try:
        return "ok:" + str(f(*args, **kwargs))
    except NativeCallError as e:
        return f"err:{e.args[0]}: {e.args[1]}"
    except Exception as e:  # noqa: BLE001 - errors are compared too
        return f"err:{type(e).__name__}: {e}"


def unsupported_in_c(c: str) -> bool:
    """C reports the call unsupported natively (a capability gap, not a
    difference)."""
    from just.native.native_parity import unsupported_in_c as f

    return f(c)


def compare(items=None, functions=FUNCTIONS) -> tuple[list, int, dict]:
    """Differences ``(function, settings, srepr, python, c)``, the number of
    comparisons, and C's unsupported counts per function."""
    from sympy_bela.sympy.printing.pretty.pretty_symbology import pretty_use_unicode

    # A fresh process's global Unicode flag (tests may change it).
    flag = pretty_use_unicode(True)
    try:
        return _compare(items, functions)
    finally:
        pretty_use_unicode(flag)


def _compare(items, functions) -> tuple[list, int, dict]:
    import sympy_bela.sympy as sympy_bela
    from sympy_bela._sympy_bela import _native_call_as_c
    from sympy_bela.sympy import sympify

    diffs: list = []
    unsupported: dict = {}
    n = 0
    values = []
    for s in items if items is not None else corpus():
        try:
            e = sympify(s)
        except Exception:  # noqa: BLE001,S112 - not every srepr parses back
            continue
        if hasattr(e, "as_immutable") and not getattr(e, "is_Atom", False):
            e = e.as_immutable()  # C's matrices are immutable
        values.append((s, e))
    if items is None:
        ns = {"x": sympy_bela.Symbol("x"), "y": sympy_bela.Symbol("y"), "S": sympy_bela.S}
        values += [(f"py:{s}", eval(s, ns)) for s in PYTHON_VALUES]
    for s, e in values:
        for name, settings in functions:
            f = getattr(sympy_bela, name)
            py = outcome(f, e, **settings)
            c = outcome(_native_call_as_c, name, (e,), settings)
            n += 1
            if unsupported_in_c(c):
                unsupported[name] = unsupported.get(name, 0) + 1
                continue
            if py != c:
                diffs.append((name, settings, s, py, c))
    return diffs, n, unsupported


def printing_key(d) -> str:
    """A printing difference's line in the known list."""
    name, settings, src = d[0], d[1], d[2]
    opts = ",".join(f"{k}={v!r}" for k, v in sorted(settings.items()))
    return f"print\t{name}({opts})\t{src}"


def known() -> set[str]:
    if not KNOWN.exists():
        return set()
    lines = KNOWN.read_text(encoding="utf-8").splitlines()
    return {ln for ln in lines if ln and not ln.startswith("#")}


def current() -> set[str]:
    """Every difference now, as known-list lines."""
    diffs, _, _ = compare()
    return {printing_key(d) for d in diffs}


def main() -> None:
    p = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    p.add_argument("--harvest", action="store_true", help="rebuild the corpus")
    p.add_argument(
        "--write-known",
        action="store_true",
        help="record the current differences as the known list",
    )
    p.add_argument("--show", type=int, default=40, help="differences to print")
    args = p.parse_args()
    if args.harvest:
        items = harvest()
        CORPUS.write_text("\n".join(items) + "\n", encoding="utf-8")
        print(f"wrote {len(items)} expressions to {CORPUS.relative_to(ROOT)}")
        return
    if args.write_known:
        lines = sorted(current())
        KNOWN.write_text(
            "# Differences between the Python adapter's default path and C\n"
            "# (just/coverage/print_parity.py). A burn-down list: fix one, remove it.\n"
            + "".join(ln + "\n" for ln in lines),
            encoding="utf-8",
        )
        print(f"wrote {len(lines)} known differences to {KNOWN.relative_to(ROOT)}")
        return
    diffs, n, unsupported = compare()
    by: dict = {}
    for d in diffs:
        by[d[0]] = by.get(d[0], 0) + 1
    print(f"{n} comparisons, {len(diffs)} differences: {by}")
    print(f"C unsupported: {unsupported}")
    for name, settings, s, py, c in diffs[: args.show]:
        print(f"--- {name}{settings or ''} {s}\n  py: {py[:300]!r}\n  c:  {c[:300]!r}")
    sys.exit(1 if diffs else 0)


if __name__ == "__main__":
    main()
