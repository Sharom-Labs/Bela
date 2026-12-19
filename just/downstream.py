# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Compare a trusted local project's pytest suite with SymPy and bela.

Example (use a fresh output directory):
    just downstream checkout --output target/report --bela-path python \
        -- python -m pytest -q tests

Both arms use one fresh dependency environment and separate source copies. The
bela arm uses the strict alias with no fallback, including in ordinary Python
children. This runs upstream code; the subprocess boundary is not a sandbox.
"""

import argparse
import collections
import hashlib
import json
import math
import os
import shutil
import signal
import subprocess
import sys
import tarfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORKER = Path(__file__).with_name("downstream_worker.py")

SITE = """\
import os
import traceback
try:
    from sympy_bela import install_as_sympy
    install_as_sympy()
except BaseException:
    traceback.print_exc()
    os._exit(125)  # site normally ignores import errors; never fall back to SymPy.
"""


def write_json(path, value):
    temporary = path.with_suffix(".tmp")
    temporary.write_text(
        json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    temporary.replace(path)


def append(path, value):
    with path.open("a", encoding="utf-8") as stream:
        stream.write(json.dumps(value, sort_keys=True) + "\n")


def copy_project(source, destination):
    if source.is_dir():
        if destination.is_relative_to(source):
            raise ValueError("output must be outside the project checkout")
        shutil.copytree(
            source,
            destination,
            ignore=shutil.ignore_patterns(
                ".git",
                ".venv",
                ".pytest_cache",
                "__pycache__",
                ".tox",
                ".nox",
            ),
        )
    else:
        destination.mkdir()

        # Reject links, devices and paths outside the extraction root.
        def regular(member, path):
            if not (member.isfile() or member.isdir()):
                raise ValueError(
                    f"sdist member is not a file or directory: {member.name}"
                )
            return tarfile.data_filter(member, path)

        with tarfile.open(source, "r:*") as archive:
            archive.extractall(destination, filter=regular)
        children = list(destination.iterdir())
        if len(children) == 1 and children[0].is_dir():
            return children[0]
    return destination


def terminate(process):
    if os.name == "nt":
        try:
            subprocess.run(
                ["taskkill", "/F", "/T", "/PID", str(process.pid)],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                timeout=5,
            )
        except (OSError, subprocess.TimeoutExpired):
            pass
        if process.poll() is None:
            process.kill()
    else:
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
    process.wait(timeout=5)


def command(argv, *, cwd, env, log, seconds):
    if seconds <= 0:
        return "budget", 0.0
    start = time.monotonic()
    group = (
        {"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP}
        if os.name == "nt"
        else {"start_new_session": True}
    )
    with log.open("wb") as stream:
        process = subprocess.Popen(
            argv,
            cwd=cwd,
            env=env,
            stdin=subprocess.DEVNULL,
            stdout=stream,
            stderr=subprocess.STDOUT,
            **group,
        )
        try:
            status = process.wait(timeout=seconds)
        except subprocess.TimeoutExpired:
            terminate(process)
            status = "timeout"
        except BaseException:
            terminate(process)
            raise
        if (
            os.name != "nt"
        ):  # dispose of background descendants even after a normal exit
            terminate(process)
    return status, round(time.monotonic() - start, 4)


def test_status(run, node):
    if run["exit"] in {"timeout", "budget"}:
        return run["exit"]
    phases = run.get("phases", [])
    if (
        run["exit"] not in (0, 1)
        or run.get("collection_errors")
        or not phases
        or any(p["node"] != node for p in phases)
        or [p["phase"] for p in phases if p["phase"] != "call"] != ["setup", "teardown"]
    ):
        return "error"
    if any(p["status"] == "failed" for p in phases):
        return "failed" if run["exit"] == 1 else "error"
    if run["exit"] != 0:
        return "error"
    if any(p["status"] == "skipped" or p["xfail"] is not None for p in phases):
        return "skipped"
    return (
        "passed"
        if [p["phase"] for p in phases] == ["setup", "call", "teardown"]
        else "error"
    )


def classify(first, second=None, *, proof=None):
    if first == ("passed", "passed"):
        return "pass"
    if first == ("skipped", "skipped"):
        return "skipped"
    if first != second:
        return "inconclusive"
    # A differential rerun establishes a compatibility regression, not a
    # mathematical oracle. A SymPy bug requires a separate reviewed witness.
    if proof and first in {("failed", "passed"), ("failed", "failed")}:
        return "sympy_bug"
    if first == ("passed", "failed"):
        return "bela_regression"
    return "inconclusive"


class Run:
    def __init__(self, args, options):
        self.args, self.options = args, options
        self.output = args.output.resolve()
        self.start = time.monotonic()
        self.end = self.start + args.total_seconds
        self.output.mkdir(parents=True)
        (self.output / "logs").mkdir()
        self.journal = self.output / "results.jsonl"
        self.env = os.environ.copy()
        for name in ("PYTHONPATH", "PYTHONHOME", "PYTEST_ADDOPTS", "VIRTUAL_ENV"):
            self.env.pop(name, None)
        self.env.update(
            PYTHONHASHSEED="0", PYTHONNOUSERSITE="1", PYTEST_DISABLE_PLUGIN_AUTOLOAD="1"
        )
        self.proofs = (
            json.loads(args.sympy_bugs.read_text(encoding="utf-8"))
            if args.sympy_bugs
            else {}
        )
        if not isinstance(self.proofs, dict) or not all(
            isinstance(v, str) and v.strip() for v in self.proofs.values()
        ):
            raise ValueError(
                "--sympy-bugs must map exact node IDs to independent evidence references"
            )

    def invoke(self, cmd, key, *, limit, cwd, env):
        log = self.output / "logs" / (key + ".log")
        code, elapsed = command(
            cmd,
            cwd=cwd,
            env=env,
            log=log,
            seconds=min(limit, self.end - time.monotonic()),
        )
        return {
            "exit": code,
            "seconds": elapsed,
            "log": str(log.relative_to(self.output)),
        }

    def prepare(self):
        src = self.args.source.resolve(strict=True)
        write_json(
            self.output / "run.json",
            {
                "project": str(src),
                "python": self.args.python,
                "sympy": self.args.sympy,
                "bela_path": str(self.args.bela_path.resolve()),
                "dependencies": self.args.dep,
                "options": self.options,
                "test_seconds": self.args.test_seconds,
                "total_seconds": self.args.total_seconds,
                "setup_seconds": self.args.setup_seconds,
                "sympy_bug_evidence": self.proofs,
            },
        )
        # Put potentially slow sdist extraction / checkout copying under a deadline too.
        for backend in ("sympy", "sympy_bela"):
            dest = self.output / backend
            log = self.setup(
                [sys.executable, __file__, "--copy", str(src), str(dest)],
                f"copy-{backend}",
            )
            self.projects[backend] = Path(log.read_text(encoding="utf-8").strip())
        venv = self.output / "venv"
        self.setup(["uv", "venv", "--python", self.args.python, str(venv)], "venv")
        self.python = venv / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
        pin = self.output / "constraints.txt"
        pin.write_text(f"sympy=={self.args.sympy}\n", encoding="utf-8")
        self.setup(
            [
                "uv",
                "pip",
                "install",
                "--python",
                str(self.python),
                "-c",
                str(pin),
                f"sympy=={self.args.sympy}",
                *self.args.dep,
            ],
            "dependencies",
        )
        self.setup(["uv", "pip", "freeze", "--python", str(self.python)], "freeze")
        self.site = self.output / "alias"
        self.site.mkdir()
        (self.site / "sitecustomize.py").write_text(SITE, encoding="utf-8")

    def setup(self, cmd, key):
        run = self.invoke(
            cmd, key, limit=self.args.setup_seconds, cwd=self.output, env=self.env
        )
        append(self.journal, {"kind": "setup", "step": key, **run})
        if run["exit"] != 0:
            raise RuntimeError(f"{key}: {run['exit']}; see {self.output / run['log']}")
        return self.output / run["log"]

    def worker(self, backend, node=None, attempt=0):
        key = (
            "collect"
            if node is None
            else hashlib.sha256(node.encode()).hexdigest()[:24]
        )
        key = f"{backend}-{key}-{attempt}"
        result = self.output / "logs" / (key + ".json")
        env = self.env.copy()
        project = self.projects[backend]
        paths = [project / "src"]
        if backend == "sympy_bela":
            paths[0:0] = [self.site, self.args.bela_path.resolve()]
        env["PYTHONPATH"] = os.pathsep.join(map(str, paths))
        env["PATH"] = os.pathsep.join((str(self.python.parent), env.get("PATH", "")))
        run = self.invoke(
            [
                str(self.python),
                str(WORKER),
                backend,
                self.args.sympy,
                str(result),
                node or "",
                *self.options,
            ],
            key,
            limit=self.args.setup_seconds if node is None else self.args.test_seconds,
            cwd=project,
            env=env,
        )
        if result.exists():
            data = json.loads(result.read_text(encoding="utf-8"))
            if run["exit"] == data["exit"]:
                run.update(data)
        return run

    def compare(self):
        self.projects = {}
        self.prepare()
        collected, collections_ok = {}, {}
        for backend in ("sympy", "sympy_bela"):
            run = self.worker(backend)
            append(self.journal, {"kind": "collection", "backend": backend, **run})
            collected[backend] = set(run.get("items", []))
            collections_ok[backend] = run["exit"] in (0, 5) and not run.get(
                "collection_errors"
            )
        counts = collections.Counter()
        for node in sorted(set.union(*collected.values())):
            runs = []
            for attempt in range(2):
                pair = {}
                for backend, items in collected.items():
                    if node not in items:
                        pair[backend] = {"status": "not_collected"}
                    else:
                        run = self.worker(backend, node, attempt)
                        pair[backend] = {**run, "status": test_status(run, node)}
                    append(
                        self.journal,
                        {
                            "kind": "test",
                            "backend": backend,
                            "node": node,
                            "attempt": attempt,
                            **pair[backend],
                        },
                    )
                runs.append(tuple(r["status"] for r in pair.values()))
                if not all(s in {"passed", "failed"} for s in runs[0]) or runs[0] == (
                    "passed",
                    "passed",
                ):
                    break
            proof = self.proofs.get(node)
            verdict = classify(*runs, proof=proof)
            counts[verdict] += 1
            append(
                self.journal,
                {
                    "kind": "comparison",
                    "node": node,
                    "outcomes": runs,
                    "classification": verdict,
                    "sympy_bug_evidence": proof,
                },
            )
        return {
            "counts": dict(counts),
            "collected": {k: len(v) for k, v in collected.items()},
            "collection_ok": collections_ok,
            "complete": all(collections_ok.values())
            and any(collected.values())
            and time.monotonic() < self.end,
            "seconds": round(time.monotonic() - self.start, 3),
        }


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    if argv and argv[0] == "--copy":
        print(copy_project(*map(Path, argv[1:])))
        return 0
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="local checkout or .tar.gz sdist")
    parser.add_argument(
        "--output",
        type=Path,
        required=True,
        help="new artifact directory under target/",
    )
    parser.add_argument(
        "--bela-path",
        type=Path,
        default=ROOT / "python",
        help="directory containing the built sympy_bela package",
    )
    parser.add_argument("--sympy", default="1.14.0", help="exact SymPy version")
    parser.add_argument("--python", default="3.12", help="uv interpreter selector")
    parser.add_argument(
        "--dep",
        action="append",
        default=["pytest==9.0.2"],
        help="additional dependency, repeatable",
    )
    parser.add_argument(
        "--sympy-bugs", type=Path, help="reviewed node-ID-to-evidence JSON map"
    )
    parser.add_argument("--test-seconds", default=20, type=float)
    parser.add_argument("--setup-seconds", default=180, type=float)
    parser.add_argument("--total-seconds", default=3300, type=float)
    pos = argv.index("--") if "--" in argv else len(argv)
    args = parser.parse_args(argv[:pos])
    tail = argv[pos + 1 :]
    if tail[:3] == ["python", "-m", "pytest"]:
        options = tail[3:]
    elif tail[:1] == ["pytest"]:
        options = tail[1:]
    else:
        parser.error(
            "provide a serial pytest command after -- (pytest or python -m pytest)"
        )
    if not all(
        math.isfinite(t) and t > 0
        for t in (args.test_seconds, args.setup_seconds, args.total_seconds)
    ):
        parser.error("deadlines must be positive and finite")
    if args.output.resolve().is_relative_to(args.source.resolve()):
        parser.error("output must be outside the project checkout")
    try:
        run = Run(args, options)
    except (ValueError, OSError) as exc:
        parser.error(str(exc))
    try:
        summary = run.compare()
    except (ValueError, RuntimeError, OSError) as exc:
        write_json(run.output / "summary.json", {"error": str(exc)})
        print(str(exc), file=sys.stderr)
        return 1
    write_json(run.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))
    return 0 if summary["complete"] else 1


if __name__ == "__main__":
    sys.exit(main())
