# /// script
# requires-python = ">=3.12"
# ///
"""API-surface conformance: compare every public SymPy name with bela.

Walks SymPy's public modules and checks that ``sympy_bela.<same path>`` exposes
the same names with the same kind, signature, MRO, public members and
cross-module identity. It measures; it fixes nothing.

Modules: every importable ``sympy`` module found on disk, except files
under ``tests``/``benchmarks`` directories, ``conftest``, any
``_``-prefixed (private) package or module, and the ``sympy.testing``
harness. Modules that fail to import under SymPy (optional dependencies
such as pyglet or antlr) are listed separately, not counted as gaps.

Public names: the module's ``__all__`` if defined, else the non-underscore
names it defines itself (top-level def/class/assignment in its source, so
imported names are excluded).

Per name, issues (a name may have several):
  missing_module / bela_import_error  bela module absent / fails to import
  missing_name             attribute absent from the bela module
  kind_mismatch            module/class/function/instance:<type> differ
  signature_mismatch       function parameters (name, kind, default) differ
  init_signature_mismatch  same, for a class's call signature
  init_signature_hidden    inspect.signature(cls) differs, but the class's
                           own (e.g. native) __new__/__init__ matches SymPy
  signature_unavailable    inspect.signature fails on a side (not a gap)
  mro_mismatch             public library/builtin base names differ
                           (bela's native sympy_bela._sympy_bela bases are ignored)
  missing_members          public dir() attributes of the SymPy class that
                           bela neither lists in dir() nor resolves by getattr
  identity_split           one SymPy object, several bela objects
  sympy_object             bela exports SymPy's own object

Per module, a separate gap:
  extra_name               a public name of the bela module that SymPy's
                           same module lacks: a dir() attribute (other than
                           a submodule SymPy also has) or an __all__ entry
                           SymPy's __all__ lacks (marked "in __all__": a
                           star import takes it and may shadow builtins)

    uv run just/coverage/api_surface.py                       # summary
    uv run just/coverage/api_surface.py --module sympy.core   # one subtree
    uv run just/coverage/api_surface.py --json out.json       # full detail
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import os
import queue
import subprocess
import threading

from just.coverage._api_surface_rules import top_level
from just.coverage._api_surface_summary import attach_identity, print_summary

ROOT = Path(__file__).resolve().parents[2]
PY = ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
PROBE = Path(__file__).resolve().parents[2] / "just/coverage/_api_surface_probe.py"
MARK = "@@API "


def _reader(stream, q):
    for line in stream:
        if line.startswith(MARK):
            q.put(json.loads(line[len(MARK) :]))
    q.put(None)


def run_probe(args: list[str], timeout: float):
    """Yield probe messages; on a silent gap longer than ``timeout`` the
    child is killed and a {"timeout": True} message ends the stream."""
    proc = subprocess.Popen(
        [str(PY), str(PROBE), *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        stdin=subprocess.DEVNULL,
        text=True,
        encoding="utf-8",
        errors="replace",
        cwd=ROOT,
    )
    q: queue.Queue = queue.Queue()
    threading.Thread(target=_reader, args=(proc.stdout, q), daemon=True).start()
    try:
        while True:
            try:
                msg = q.get(timeout=timeout)
            except queue.Empty:
                yield {"timeout": True}
                return
            if msg is None:
                return
            yield msg
    finally:
        proc.kill()
        proc.wait()


def collect(module: str | None, timeout: float, max_restarts: int = 10) -> dict:
    """Run the probe, restarting it without any module that hangs."""
    base = ["--module", module] if module else []
    skipped: list[str] = []
    for _ in range(max_restarts + 1):
        records, versions, identity, current = [], {}, None, None
        timed_out = False
        for msg in run_probe([*base, "--skip", *skipped], timeout):
            if "timeout" in msg:
                timed_out = True
            elif "begin" in msg:
                current = msg["begin"]
            elif "record" in msg:
                records.append(msg["record"])
                current = None
            elif "versions" in msg:
                versions = msg["versions"]
            elif "identity_splits" in msg:
                identity = msg["identity_splits"]
        if identity is not None:
            break
        if current is None:
            why = (
                f"went silent for {timeout}s outside any module (raise --timeout)"
                if timed_out
                else "exited without a result (does the venv import sympy_bela?)"
            )
            sys.exit(f"api_surface: probe {why}")
        skipped.append(current)
    timeouts = [
        {"module": m, "status": "timeout", "names": [], "deprecated": False}
        for m in skipped
    ]
    records = sorted(records + timeouts, key=lambda r: r["module"])
    attach_identity(records, identity or [])
    return {
        "versions": versions,
        "timeout_seconds": timeout,
        "module_filter": module,
        "modules": records,
        "identity_splits": identity or [],
    }


def main() -> None:
    p = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    p.add_argument("--module", help="only this SymPy module and its submodules")
    p.add_argument("--json", metavar="PATH", help="write full detail as JSON")
    p.add_argument("--top", type=int, default=20, help="rows in the top-gap lists")
    p.add_argument(
        "--timeout", type=float, default=120, help="seconds one module may take"
    )
    args = p.parse_args()
    if not PY.exists():
        sys.exit(f"api_surface: {PY} missing; run `just build-ext` first")
    data = collect(args.module, args.timeout)
    for r in data["modules"]:
        r["top_level"] = top_level(r["module"])
    if args.json:
        Path(args.json).write_text(
            json.dumps(data, indent=1, sort_keys=True) + "\n", encoding="utf-8"
        )
    print_summary(data, args.top)


if __name__ == "__main__":
    main()
