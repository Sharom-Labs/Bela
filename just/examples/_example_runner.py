"""Run one example (Jupyter notebook, marimo notebook or script) and record
what each cell shows, for comparing bela with SymPy (tests/py/examples/test_examples.py)
and for ``just examples``.

    python just/examples/_example_runner.py jupyter examples/jupyter/spin.ipynb
    python just/examples/_example_runner.py marimo examples/marimo/spin.py --engine sympy
    python just/examples/_example_runner.py script examples/scripts/beginner/basic.py --json OUT

``--engine sympy`` runs the same source with its ``sympy_bela`` imports turned
into ``sympy`` imports (only ``import``/``from`` statements change; strings
such as ``format='sympy'`` stay). The record is JSON: a list of cells, each
with the ordered stdout/display events, the warnings raised, the error (type
and message) and the result. Things that legitimately differ between two
runs are normalised: object addresses, and the order of a set's elements.

A Jupyter notebook runs cell by cell in an in-process IPython shell, as a
kernel runs it (magics, ``_``, ``display``, the formatters ``init_printing``
registers). A marimo notebook runs as ``App.run()`` runs it, cells in
marimo's order, with each cell's last expression as its output. A script
runs as ``python script.py`` runs it. Notebooks run in their own directory.
Rewritten script/marimo copies live under ``target/tool-tmp/``.
Every run uses matplotlib's Agg
backend, so plots render off screen.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))





import argparse
import io
import json
import os
import re
import signal
import time
import warnings
from contextlib import contextmanager, redirect_stderr, redirect_stdout

from just.runtime.portable import deadline
from just.runtime.workspace_tmp import workspace_tempdir

DIALECT = re.compile(r"\bsympy_bela\.sympy\b")
ADDRESS = re.compile(r"\b0x[0-9a-fA-F]{6,}\b")
ANSI = re.compile(r"\x1b\[[0-9;]*m")


def to_engine(source: str, engine: str) -> str:
    """``source`` with its bela dialect references routed to ``engine``."""
    if engine == "sympy_bela":
        return source
    return DIALECT.sub(engine, source)


def _top_level_split(body: str) -> list[str] | None:
    """``body`` split at its top-level commas; None when it has a
    top-level colon (a dict, not a set)."""
    parts, depth, start = [], 0, 0
    for i, ch in enumerate(body):
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
        elif depth == 0 and ch == ":":
            return None
        elif depth == 0 and ch == ",":
            parts.append(body[start:i].strip())
            start = i + 1
    parts.append(body[start:].strip())
    return parts


def _sorted_set_line(line: str) -> str:
    """A printed set's elements (a whole line ``{a, b, c}``) sorted: set
    order follows hashes, which differ between engines."""
    if not (line.startswith("{") and line.endswith("}")) or len(line) < 3:
        return line
    parts = _top_level_split(line[1:-1])
    return line if parts is None else "{" + ", ".join(sorted(parts)) + "}"


def normalise(text: str) -> str:
    text = ADDRESS.sub("0x?", text)
    return "\n".join(_sorted_set_line(line) for line in text.split("\n"))


def _text(value, fn) -> str:
    try:
        return normalise(fn(value))
    except Exception as e:  # noqa: BLE001 - a broken repr is an outcome too
        return f"<{fn.__name__} raised {type(e).__name__}: {e}>"


def describe(value) -> dict | None:
    """A value's repr and str; a set's elements sorted, since set order
    follows hashes, which differ between engines."""
    if value is None:
        return None
    if isinstance(value, (set, frozenset)):
        return {
            "type": type(value).__name__,
            "items": sorted(_text(v, repr) for v in value),
        }
    return {"repr": _text(value, repr), "str": _text(value, str)}


PATH = re.compile(r"\(/[^()]*\.py\)|\([A-Za-z]:\\[^()]*\.py\)")


def _error(exc: BaseException | None) -> dict | None:
    """An exception's type and message; a message naming a module names
    the engine's own package (``sympy_bela.x`` for ``sympy.x``) and file."""
    if exc is None:
        return None
    message = PATH.sub("(<file>)", normalise(str(exc)))
    return {
        "type": type(exc).__name__,
        "message": re.sub(r"\bsympy_bela(\.sympy)?\b", "sympy", message),
    }


class _Events(io.TextIOBase):
    """stdout that keeps prints and displays in the order they happen."""

    def __init__(self):
        self.events: list[list] = []

    def writable(self):
        return True

    def write(self, s):
        if self.events and self.events[-1][0] == "stdout":
            self.events[-1][1] += s
        else:
            self.events.append(["stdout", s])
        return len(s)

    def display(self, bundle):
        self.events.append(["display", bundle])

    def pager(self, text):
        self.events.append(["pager", normalise(ANSI.sub("", text))])

    def take(self):
        events, self.events = self.events, []
        return [[k, normalise(v) if k == "stdout" else v] for k, v in events]


def _bundle(data: dict, value=None) -> dict:
    """The parts of a display mimebundle compared: the text forms, and only
    the presence of images (rendered pixels are not compared)."""
    out = {}
    for mime, content in sorted(data.items()):
        if mime.startswith("text/"):
            out[mime] = normalise(content)
        else:
            out[mime] = "<present>"
    if isinstance(value, (set, frozenset)):
        out["text/plain"] = describe(value)
    return out


class CellTimeout(BaseException):
    """A cell ran past ``EXAMPLE_CELL_TIMEOUT`` seconds (BaseException, so
    library ``except Exception`` handlers don't swallow it)."""


@contextmanager
def _deadline():
    """Interrupt a cell running past ``EXAMPLE_CELL_TIMEOUT`` seconds
    (SIGALRM where it exists, else a watchdog thread that cannot interrupt
    native code)."""
    seconds = float(os.environ.get("EXAMPLE_CELL_TIMEOUT", "0"))
    if not seconds:
        yield
        return
    if not hasattr(signal, "SIGALRM"):
        with deadline(seconds, CellTimeout, thread=True):
            yield
        return

    def expire(*_):
        raise CellTimeout(f"cell ran past {seconds:g} s")

    previous = signal.signal(signal.SIGALRM, expire)
    signal.setitimer(signal.ITIMER_REAL, seconds)
    try:
        yield
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, previous)


def _warnings(caught) -> list:
    return [[w.category.__name__, normalise(str(w.message))] for w in caught]


def run_jupyter(path: Path, engine: str) -> list:
    import nbformat
    from IPython.core.displaypub import DisplayPublisher
    from IPython.core.interactiveshell import InteractiveShell

    nb = nbformat.read(path, as_version=4)
    shell = InteractiveShell.instance()
    events = _Events()

    class Publisher(DisplayPublisher):
        def publish(self, data, metadata=None, source=None, **kwargs):
            events.display(_bundle(data))

    shell.display_pub = Publisher(shell=shell)

    def show_in_pager(self, data, start=0, screen_lines=0):
        events.pager(data.get("text/plain", "") if isinstance(data, dict) else data)

    # What ``name?``/``name??`` would page (a kernel shows it in a pane).
    shell.set_hook("show_in_pager", show_in_pager)
    # Errors are recorded from the execution result, not printed tracebacks.
    shell.showtraceback = lambda *a, **k: None
    shell.showsyntaxerror = lambda *a, **k: None
    # The result is recorded below instead of printed as Out[n].
    shell.displayhook.write_output_prompt = lambda: None
    shell.displayhook.write_format_data = lambda *a, **k: None

    cells = []
    trace = os.environ.get("EXAMPLE_TRACE") and sys.stderr
    for cell in nb.cells:
        if cell.cell_type != "code":
            continue
        if trace:
            start = time.perf_counter()
            trace.write(f"cell {len(cells)}: {cell.source[:60]!r}\n")
        with (
            warnings.catch_warnings(record=True) as caught,
            redirect_stdout(events),
            redirect_stderr(io.StringIO()),
        ):
            warnings.simplefilter("always")
            with _deadline():
                result = shell.run_cell(
                    to_engine(cell.source, engine), store_history=True
                )
        if trace:
            trace.write(f"  {time.perf_counter() - start:.2f}s\n")
        value = result.result
        shown = None
        if value is not None:
            data, _ = shell.display_formatter.format(value)
            shown = _bundle(data, value)
        cells.append(
            {
                "events": events.take(),
                "warnings": _warnings(caught),
                "error": _error(result.error_before_exec or result.error_in_exec),
                "result": describe(value),
                "shown": shown,
            }
        )
    return cells


def run_marimo(path: Path, engine: str) -> list:
    import marimo  # noqa: F401 - the notebook imports it too

    source = to_engine(path.read_text(encoding="utf-8"), engine)
    with workspace_tempdir("bela-example-") as tmp:
        copy = Path(tmp) / path.name
        copy.write_text(source, encoding="utf-8")
        namespace = {"__name__": "example_notebook", "__file__": str(copy)}
        out = io.StringIO()
        with (
            warnings.catch_warnings(record=True) as caught,
            redirect_stdout(out),
            redirect_stderr(io.StringIO()),
        ):
            warnings.simplefilter("always")
            exec(compile(source, str(copy), "exec"), namespace)  # noqa: S102
            app = namespace["app"]
            try:
                outputs, _ = app.run()
                error = None
            except Exception as e:  # noqa: BLE001
                outputs, error = (), e
    return [
        {
            "events": [["stdout", normalise(out.getvalue())]],
            "warnings": _warnings(caught),
            "error": _error(error),
            "outputs": [describe(v) for v in outputs],
        }
    ]


def run_script(path: Path, engine: str) -> list:
    import runpy

    source = to_engine(path.read_text(encoding="utf-8"), engine)
    with workspace_tempdir("bela-example-") as tmp:
        copy = Path(tmp) / path.name
        copy.write_text(source, encoding="utf-8")
        out = io.StringIO()
        error = None
        argv = sys.argv
        sys.argv = [str(copy)]
        with (
            warnings.catch_warnings(record=True) as caught,
            redirect_stdout(out),
            redirect_stderr(io.StringIO()),
        ):
            warnings.simplefilter("always")
            try:
                runpy.run_path(str(copy), run_name="__main__")
            except (Exception, SystemExit) as e:  # noqa: BLE001
                error = e
            finally:
                sys.argv = argv
    return [
        {
            "events": [["stdout", normalise(out.getvalue())]],
            "warnings": _warnings(caught),
            "error": _error(error),
        }
    ]


RUNNERS = {"jupyter": run_jupyter, "marimo": run_marimo, "script": run_script}


def check_engine(engine: str) -> None:
    """Refuse a record made with the other package, or with both: a record
    of the wrong engine would be compared with itself."""
    loaded = {
        name: any(m == name or m.startswith(f"{name}.") for m in sys.modules)
        for name in ("sympy_bela", "sympy")
    }
    if loaded != {name: name == engine for name in loaded}:
        used = [name for name, there in loaded.items() if there]
        raise SystemExit(f"a record of {engine} was made with {used or 'neither'}")


def run(kind: str, path: Path, engine: str) -> list:
    os.environ["MPLBACKEND"] = "Agg"
    path = Path(path).resolve()
    if kind != "script":
        # A notebook runs in its own directory, as Jupyter and marimo run
        # it (a notebook may read a file next to it).
        os.chdir(path.parent)
    record = RUNNERS[kind](path, engine)
    check_engine(engine)
    return record


def main() -> None:
    if not sys.flags.utf8_mode:
        # Python's UTF-8 mode, so what an example shows doesn't depend on the
        # locale (a file opened without an encoding says encoding='utf-8').
        import subprocess

        cmd = [sys.executable, "-X", "utf8", *sys.argv]
        sys.exit(subprocess.call(cmd))
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("kind", choices=sorted(RUNNERS))
    parser.add_argument("path", type=Path)
    parser.add_argument("--engine", choices=("sympy_bela", "sympy"), default="sympy_bela")
    parser.add_argument("--json", type=Path, help="write the record here")
    args = parser.parse_args()
    record = run(args.kind, args.path, args.engine)
    text = json.dumps(record, indent=1, sort_keys=True)
    if args.json:
        args.json.write_text(text, encoding="utf-8")
    else:
        print(text)
    sys.stdout.flush()
    # The record is the whole output: skip exit handlers an example
    # registered (init_session's prints "Exiting ..." in IPython).
    os._exit(0)


if __name__ == "__main__":
    main()
