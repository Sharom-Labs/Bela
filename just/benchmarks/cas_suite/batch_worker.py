"""Integrate a batch of problems in one process, one JSON event per problem.

Protocol (stdout lines prefixed ``CAS_EVENT ``): after a config line on
stdin the worker emits ``ready``; then for every problem line it emits one
``result``. The parent enforces the per-problem timeout by killing this
process (and its children, e.g. FriCAS) and starting a fresh one for the
rest of the batch. Run as ``python -m just.benchmarks.cas_suite.batch_worker``.

Systems: ``sympy`` (``sympy.integrate``), ``sympy_bela`` (default
``sympy_bela.integrate``) and ``fricas`` (``integrate`` in a FriCAS session driven over a pipe).
Inputs are parsed from their AST; downloaded text is never evaluated.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import time

from .convert import first_of_list, from_fricas, to_fricas
from .worker import parse_expression

PREFIX = "CAS_EVENT "
PROMPT = re.compile(r"^(?:\(\d+\) -> )+")


def emit(**event):
    sys.stdout.write(PREFIX + json.dumps(event) + "\n")
    sys.stdout.flush()


class PythonSystem:
    def __init__(self, system):
        if system == "sympy":
            import sympy as s

            self.integrate = s.integrate
            version = s.__version__
        else:
            import sympy_bela.sympy as s

            version = s.__version__
            self.integrate = s.integrate
        self.s = s
        self.info = {
            "version": version,
            "module_file": getattr(s, "__file__", None),
            "python": sys.executable,
            "python_version": sys.version.split()[0],
            "sympy_ground_types": os.environ.get("SYMPY_GROUND_TYPES"),
        }

    def run(self, problem):
        s = self.s
        f = parse_expression(problem["integrand"], s)
        x = s.Symbol(problem["variable"])
        wall, cpu = time.perf_counter(), time.process_time()
        result = self.integrate(f, x)
        wall, cpu = time.perf_counter() - wall, time.process_time() - cpu
        return {
            "result": str(result),
            "unevaluated": bool(result.has(s.Integral)),
            "integration_wall_seconds": wall,
            "integration_cpu_seconds": cpu,
        }


class FricasSystem:
    """One FriCAS session per batch; markers delimit each problem's output."""

    INIT = (
        ")set output algebra off",
        ")set messages type off",
        ")set messages autoload off",
        ")set message prompt none",
        ")set output length 245",
    )

    def __init__(self, system):
        exe = os.environ.get("BELA_FRICAS") or shutil.which("fricas")
        if not exe:
            raise RuntimeError("fricas executable not found")
        self.proc = subprocess.Popen(
            [exe, "-nosman"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        banner = self._send(self.INIT, "READY")
        version = next(
            (
                line.split("Version:")[-1].strip()
                for line in banner
                if "Version:" in line
            ),
            None,
        )
        self.info = {"version": version, "executable": exe}
        self.counter = 0

    def _send(self, lines, tag):
        marker = f"@@{tag}"
        self.proc.stdin.write(
            "\n".join([*lines, f'output("{marker}")$OutputPackage']) + "\n"
        )
        self.proc.stdin.flush()
        out = []
        for line in self.proc.stdout:
            line = PROMPT.sub("", line.rstrip("\n"))
            if line.strip() == marker:
                return out
            out.append(line)
        raise RuntimeError("FriCAS exited: " + " | ".join(out[-5:]))

    def run(self, problem):
        self.counter += 1
        expr = to_fricas(problem["integrand"])
        var = problem["variable"]
        tag = f"E{self.counter}"
        command = (
            f"r := integrate({expr}, {var}); "
            'output(concat("@@R", unparse(r::InputForm)))$OutputPackage'
        )
        wall = time.perf_counter()
        out = self._send([f'output("@@B{self.counter}")$OutputPackage', command], tag)
        wall = time.perf_counter() - wall
        text = None
        for i, line in enumerate(out):
            if line.strip().startswith("@@R"):
                parts = [line.strip()[3:]]
                # FriCAS wraps long strings: continuation lines start with 2 spaces.
                parts.extend(rest[2:] for rest in out[i + 1 :])
                text = "".join(parts)
                break
        if text is None:
            message = " ".join(l.strip() for l in out if l.strip())[:1000]
            raise RuntimeError(f"FriCAS error: {message}")
        text = first_of_list(text)
        converted = from_fricas(text)
        return {
            "result": converted,
            "raw_result": text,
            "unevaluated": "Integral(" in converted,
            "integration_wall_seconds": wall,
            "integration_cpu_seconds": None,
        }


def main():
    config = json.loads(sys.stdin.readline())
    system = config["system"]
    try:
        backend = (FricasSystem if system == "fricas" else PythonSystem)(system)
    except BaseException as exc:  # noqa: BLE001 -- report and exit
        emit(event="fatal", error=f"{type(exc).__name__}: {exc}"[:2000])
        return
    emit(event="ready", pid=os.getpid(), **backend.info)
    for line in sys.stdin:
        problem = json.loads(line)
        try:
            record = {"status": "returned", **backend.run(problem)}
        except BaseException as exc:  # noqa: BLE001 -- one row's failure only
            record = {"status": "error", "error": f"{type(exc).__name__}: {exc}"[:2000]}
        emit(event="result", id=problem["id"], **record)


if __name__ == "__main__":
    main()
