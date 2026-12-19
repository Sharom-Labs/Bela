# /// script
# requires-python = ">=3.12"
# ///
"""Compare SymPy's indefinite-integral producers on a Rubi test-suite slice.

Pass ``--corpus`` a FullForm test file from ``just rubi-parse --tests``.

Run with the installed project environment (``uv run --no-sync python``)
inside one CPU slot. Output is JSON; progress goes to stderr. Only producer
calls are timed. The outer case timeout bounds noncooperative producers; it
is not a claim that a timed-out integral cannot be solved.
"""

import argparse
import ast
import hashlib
import json
import math
import os
import platform
import queue
import statistics
import subprocess
import sys
import threading
import time
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ENGINES = ("manualintegrate", "risch")
HEADS = {
    "Plus": "Add",
    "Times": "Mul",
    "Power": "Pow",
    "Sqrt": "sqrt",
    "Log": "log",
    "ArcSin": "asin",
    "ArcCos": "acos",
    "ArcTan": "atan",
    "ArcSinh": "asinh",
    "ArcCosh": "acosh",
    "ArcTanh": "atanh",
    "EllipticE": "elliptic_e",
    "EllipticF": "elliptic_f",
}


def translate(lib, node):
    """Translate the corpus's exact FullForm subset, without evaluating source."""
    if isinstance(node, ast.Constant) and type(node.value) is int:
        return lib.Integer(node.value)
    if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub):
        return -translate(lib, node.operand)
    if isinstance(node, ast.Name):
        constants = {"Pi": lib.pi, "E": lib.E, "I": lib.I}
        return constants[node.id] if node.id in constants else lib.Symbol(node.id)
    if (
        isinstance(node, ast.Call)
        and isinstance(node.func, ast.Name)
        and not node.keywords
    ):
        name = node.func.id
        args = [translate(lib, arg) for arg in node.args]
        if name == "Hypergeometric2F1" and len(args) == 4:
            return lib.hyper(args[:2], args[2:3], args[3])
        if name in HEADS:
            return getattr(lib, HEADS[name])(*args)
    raise ValueError(f"unsupported FullForm input: {ast.dump(node)}")


def inputs(source):
    # Read only the integrand and variable; some reference answers contain
    # Mathematica-specific symbols such as $VersionNumber in an If branch.
    depth, fields, start = 0, [], len("List[")
    if source.startswith("List["):
        for pos in range(start, len(source)):
            token = source[pos]
            if token == "[":
                depth += 1
            elif token == "]":
                depth -= 1
            elif token == "," and depth == 0:
                fields.append(source[start:pos])
                start = pos + 1
                if len(fields) == 2:
                    integrand, variable = [
                        ast.parse(
                            field.strip().replace("[", "(").replace("]", ")"),
                            mode="eval",
                        ).body
                        for field in fields
                    ]
                    if isinstance(variable, ast.Name):
                        return integrand, variable
                    break
    raise ValueError("expected List[integrand, variable, steps, reference]")


def entire(lib, expr):
    """A sufficient (not necessary) grammar for a whole-primitive identity."""
    if expr.is_Symbol or expr.is_Rational or expr in (lib.pi, lib.E, lib.I):
        return True
    if expr.is_Add or expr.is_Mul:
        return all(entire(lib, arg) for arg in expr.args)
    if expr.is_Pow:
        base, exponent = expr.args
        return exponent.is_Integer and exponent >= 0 and entire(lib, base)
    return False


def prove(lib, integrand, x, candidate):
    if not entire(lib, integrand) or not entire(lib, candidate):
        return False
    derivative = lib.diff(candidate, x)
    return entire(lib, derivative) and lib.expand(derivative - integrand) == 0


def emit(data):
    print(json.dumps(data), flush=True)


def worker(engine, capture):
    import sympy as lib
    from sympy.integrals.risch import NonElementaryIntegral, risch_integrate

    def non_elementary(candidate):
        return candidate.has(NonElementaryIntegral)

    if engine == "risch":
        integrate = risch_integrate
    else:
        from sympy.integrals.manualintegrate import manualintegrate as integrate

    # Account for lazy engine initialization once, outside the corpus calls.
    x = lib.Symbol("x")
    start = time.process_time()
    integrate(x, x)
    emit(
        {
            "version": lib.__version__,
            "warmup_cpu_s": time.process_time() - start,
        }
    )
    for message in sys.stdin:
        index, source = json.loads(message)
        try:
            expr, variable = (translate(lib, node) for node in inputs(source))
        except Exception as error:  # noqa: BLE001 - log conversion failure per row
            emit(
                {"index": index, "status": "input-error", "error": type(error).__name__}
            )
            continue
        start_cpu, start_wall = time.process_time(), time.perf_counter()
        out = {"index": index}
        try:
            candidate = integrate(expr, variable)
        except NotImplementedError:
            out["status"] = "unsupported"
        except Exception as error:  # noqa: BLE001 - distinguish producer failures from refusals
            out.update(status="error", error=type(error).__name__)
        out["wall_s"] = time.perf_counter() - start_wall
        out["cpu_s"] = time.process_time() - start_cpu
        if "status" not in out:
            if non_elementary(candidate):
                out["status"] = "non-elementary"
            elif candidate.has(lib.Integral):
                out["status"] = "held"
            else:
                out["status"] = "candidate"
                if capture:
                    out["candidate"] = lib.srepr(candidate)
                try:
                    out["proved_entire"] = bool(prove(lib, expr, variable, candidate))
                except Exception as error:  # noqa: BLE001 - a failed check is not a proof
                    out["proof_error"] = type(error).__name__
        emit(out)


class Worker:
    def __init__(self, engine, capture):
        env = dict(os.environ, PYTHONHASHSEED="0", SYMPY_GROUND_TYPES="python")
        self.proc = subprocess.Popen(
            [sys.executable, __file__, "--worker", engine]
            + (["--capture-candidates"] if capture else []),
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            env=env,
        )
        self.lines = queue.Queue()
        self.reader = threading.Thread(target=self.read)
        self.reader.start()

    def read(self):
        for line in self.proc.stdout:
            self.lines.put(line)
        self.lines.put(None)

    def receive(self, timeout):
        line = self.lines.get(timeout=timeout)
        if line is None:
            raise RuntimeError(f"worker stopped (exit {self.proc.poll()})")
        return json.loads(line)

    def send(self, index, source):
        self.proc.stdin.write(json.dumps([index, source]) + "\n")
        self.proc.stdin.flush()

    def close(self):
        self.proc.stdin.close()
        try:
            self.proc.wait(timeout=2)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait()
        self.reader.join()
        self.proc.stdout.close()


def benchmark(engine, lines, timeout, capture):
    child = None
    starts, results = [], []
    try:
        for index, source in lines:
            if child is None:
                child = Worker(engine, capture)
                starts.append(child.receive(60))
            child.send(index, source)
            try:
                row = child.receive(timeout)
            except queue.Empty:
                child.proc.kill()
                child.close()
                child = None
                row = {"index": index, "status": "timeout"}
            if row["index"] != index:
                raise RuntimeError(f"{engine}: expected row {index}, got {row}")
            results.append(row)
            if len(results) % 100 == 0:
                print(
                    f"{engine}: {len(results)}/{len(lines)}",
                    file=sys.stderr,
                    flush=True,
                )
    finally:
        if child is not None:
            child.close()
    return {"starts": starts, "results": results}


def report(data):
    candidates = {}
    for engine, run in data["engines"].items():
        rows = run["results"]
        counts = dict(Counter(row["status"] for row in rows))
        times = sorted(row["cpu_s"] for row in rows if "cpu_s" in row)
        candidates[engine] = {
            row["index"]: row["cpu_s"] for row in rows if row["status"] == "candidate"
        }
        proved = sum(row.get("proved_entire", False) for row in rows)
        print(f"{engine}: {counts}, {proved} proved entire", file=sys.stderr)
        if times:
            print(
                f"  CPU: {sum(times):.3f} s total, {1000 * statistics.median(times):.3f} ms median, "
                f"{1000 * times[(len(times) * 9 + 9) // 10 - 1]:.3f} ms p90 (completed calls)",
                file=sys.stderr,
            )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worker", choices=ENGINES, help=argparse.SUPPRESS)
    parser.add_argument(
        "--engine", choices=ENGINES, action="append", help="default: both"
    )
    parser.add_argument("--corpus", type=Path, help="FullForm Rubi test file")
    parser.add_argument("--limit", type=int, help="prefix size for a smoke run")
    parser.add_argument(
        "--timeout", type=float, default=2, help="wall seconds per case (default: 2)"
    )
    parser.add_argument(
        "--capture-candidates",
        action="store_true",
        help="retain candidate sreprs for the independent referee",
    )
    args = parser.parse_args()
    if args.worker:
        worker(args.worker, args.capture_candidates)
        return
    if (
        not math.isfinite(args.timeout)
        or args.timeout <= 0
        or (args.limit is not None and args.limit <= 0)
    ):
        parser.error("timeout and limit must be positive")
    if args.corpus is None:
        parser.error("--corpus is required")
    corpus = args.corpus.read_bytes()
    lines = [
        line for line in corpus.decode("utf-8").splitlines() if line.startswith("List[")
    ]
    chosen = list(enumerate(lines[: args.limit]))
    data = {
        "corpus": str(args.corpus),
        "sha256": hashlib.sha256(corpus).hexdigest(),
        "cases": len(chosen),
        "timeout_s": args.timeout,
        "python": platform.python_version(),
        "platform": platform.platform(),
        "engines": {
            name: benchmark(name, chosen, args.timeout, args.capture_candidates)
            for name in args.engine or ENGINES
        },
    }
    report(data)
    json.dump(data, sys.stdout, indent=2)
    print()


if __name__ == "__main__":
    main()
