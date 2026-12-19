"""Run a small, pinned Sage interoperability matrix using only public APIs."""

import argparse
import doctest
import importlib
import json
import math
import os
import runpy
import signal
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path

SAGE_VERSION = "10.8"
SYMPY_VERSION = "1.14.0"
LANES = ("sage-default", "real-sympy", "sympy_bela")
MARKER = "BELA_SAGE_RESULT "


@dataclass(frozen=True)
class Probe:
    expression: str
    expected: str
    default_expected: str | None = None
    conversion: bool = False


PROBES = {
    "integrate-polynomial": Probe("integrate(x**2, x, **kw)", "1/3*x^3"),
    "integrate-definite": Probe("integrate(sin(x), x, ZZ(0), pi, **kw)", "2"),
    "integrate-shape": Probe(
        "integrate(x*sin(log(x)), x, **kw)",
        "-1/5*x^2*cos(log(x)) + 2/5*x^2*sin(log(x))",
        "-1/5*x^2*(cos(log(x)) - 2*sin(log(x)))",
    ),
    "integrate-special-function": Probe(
        "integrate(exp(-x**2), x, **kw)", "1/2*sqrt(pi)*erf(x)"
    ),
    "convert-to-sympy": Probe(
        "(x**2 + sin(x))._sympy_()", "x**2 + sin(x)", conversion=True
    ),
    "convert-from-sympy": Probe("SR(backend.Rational(2, 3))", "2/3", conversion=True),
    "convert-round-trip": Probe(
        "SR((x**2 + sin(x))._sympy_())", "x^2 + sin(x)", conversion=True
    ),
    "solve-quadratic": Probe("solve(x**2 - 1, x, **kw)", "[x == -1, x == 1]"),
    "limit-removable": Probe("limit(sin(x)/x, x, ZZ(0), **kw)", "1"),
    "sum-finite": Probe("symbolic_sum(n, n, ZZ(1), ZZ(5), **kw)", "15"),
}


def bootstrap(lane, data):
    """Install the chosen alias before Sage or real SymPy can import it."""
    if lane != "sympy_bela":
        return
    if any(m == "sympy" or m.startswith("sympy.") for m in sys.modules):
        raise RuntimeError("SymPy imported before the alias bootstrap")
    import sympy_bela as _extensions
    from sympy_bela import __version__ as bela_version

    data["bela_version"] = bela_version
    _extensions.install_as_sympy()


def child(lane, case):
    """One fresh Sage interpreter per lane and case, including startup."""
    data = {}
    stage = "startup"
    probe = PROBES[case]
    try:
        bootstrap(lane, data)

        from sage.version import version as sage_version

        data.update(sage_version=sage_version, python_version=sys.version.split()[0])
        if sage_version != SAGE_VERSION:
            raise RuntimeError(f"expected Sage {SAGE_VERSION}, found {sage_version}")
        from sage import all as sage

        backend = importlib.import_module("sympy")

        data["backend_version"] = backend.__version__
        aliased = bool(getattr(backend, "__bela__", False))
        if aliased != (lane == "sympy_bela"):
            raise RuntimeError("unexpected SymPy provider")
        if not aliased and backend.__version__ != SYMPY_VERSION:
            raise RuntimeError(
                f"expected SymPy {SYMPY_VERSION}, found {backend.__version__}"
            )

        namespace = {
            name: getattr(sage, name)
            for name in (
                "SR",
                "ZZ",
                "integrate",
                "solve",
                "limit",
                "sin",
                "exp",
                "log",
                "pi",
            )
        }
        namespace.update(
            backend=backend,
            symbolic_sum=sage.sum,
            x=sage.SR.var("x"),
            n=sage.SR.var("n"),
            kw={} if lane == "sage-default" else {"algorithm": "sympy"},
        )
        stage = "conversion" if probe.conversion else "operation"
        start = time.perf_counter()
        answer = eval(probe.expression, namespace)
        data["operation_seconds"] = time.perf_counter() - start
        stage = "output"
        actual = repr(answer)
        expected = (
            probe.default_expected
            if lane == "sage-default" and probe.default_expected is not None
            else probe.expected
        )
        carrier = type(answer)
        carrier_name = f"{carrier.__module__}.{carrier.__qualname__}"
        data.update(actual=actual, expected=expected, carrier=carrier_name)
        matched = doctest.OutputChecker().check_output(
            expected + "\n", actual + "\n", 0
        )
        return dict(data, status="pass" if matched else "fail")
    except Exception as exc:  # noqa: BLE001 - isolate and report host failures
        return dict(
            data,
            status="fail",
            stage=stage,
            error_type=type(exc).__name__,
            error=str(exc),
        )


def run_probe(command, lane, case, timeout):
    start = time.perf_counter()
    try:
        with subprocess.Popen(
            [*command, "-I", str(Path(__file__).resolve()), "--child", lane, case],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            errors="replace",
            start_new_session=os.name == "posix",
        ) as proc:
            try:
                stdout, stderr = proc.communicate(timeout=timeout)
            except subprocess.TimeoutExpired:
                if os.name == "posix":
                    os.killpg(proc.pid, signal.SIGKILL)
                else:
                    proc.kill()
                stdout, stderr = proc.communicate()
                outcome = {
                    "status": "fail",
                    "stage": "process",
                    "error_type": "Timeout",
                    "error": f"exceeded {timeout:g}s",
                }
            else:
                lines = [
                    s[len(MARKER) :]
                    for s in stdout.splitlines()
                    if s.startswith(MARKER)
                ]
                if proc.returncode or len(lines) != 1:
                    outcome = {
                        "status": "fail",
                        "stage": "process",
                        "error_type": "ChildProcessError",
                        "error": f"exit {proc.returncode}; {len(lines)} result records",
                    }
                else:
                    try:
                        outcome = json.loads(lines[0])
                        if not isinstance(outcome, dict) or outcome.get(
                            "status"
                        ) not in ("pass", "fail", "skip"):
                            raise ValueError("missing or unknown result status")
                    except ValueError as exc:
                        outcome = {
                            "status": "fail",
                            "stage": "process",
                            "error_type": "ProtocolError",
                            "error": str(exc),
                        }
            noise = "\n".join(
                s for s in stdout.splitlines() if not s.startswith(MARKER)
            )
            if noise:
                outcome["stdout"] = noise
            if stderr:
                outcome["stderr"] = stderr
    except OSError as exc:
        outcome = {
            "status": "fail",
            "stage": "process",
            "error_type": type(exc).__name__,
            "error": str(exc),
        }
    return dict(
        outcome,
        lane=lane,
        case=case,
        expression=PROBES[case].expression,
        wall_seconds=time.perf_counter() - start,
    )


def summarize(results):
    lanes = {}
    for row in results:
        counts = lanes.setdefault(
            row["lane"], {"pass": 0, "fail": 0, "skip": 0, "wall_seconds": 0.0}
        )
        counts[row["status"]] += 1
        counts["wall_seconds"] += row["wall_seconds"]
    return lanes


def compare(results):
    """Distinguish output/type differences from missing values or math claims."""
    baselines = {row["case"]: row for row in results if row["lane"] == "real-sympy"}
    differences = []
    for row in results:
        baseline = baselines.get(row["case"])
        if row["lane"] == "real-sympy" or not baseline or baseline["status"] != "pass":
            continue
        outcome = row["status"] if "actual" not in row else None
        if outcome is None:
            fields = []
            if row["actual"] != baseline["actual"]:
                fields.append("representation")
            carrier = row["carrier"]
            if carrier.startswith("sympy_bela."):
                carrier = "sympy." + carrier.removeprefix("sympy_bela.")
            if carrier != baseline["carrier"]:
                fields.append("carrier")
            outcome = "+".join(fields) or "identical"
        differences.append(
            {"lane": row["lane"], "case": row["case"], "outcome": outcome}
        )
    return differences


def sage_doctest(lane):
    """Invoke Sage's native doctest CLI on the installed external integrators."""
    bootstrap(lane, {})
    import sage
    import sympy
    from sage.version import version

    expected = SYMPY_VERSION if lane == "real-sympy" else f"{SYMPY_VERSION}+bela"
    if version != SAGE_VERSION or sympy.__version__ != expected:
        raise RuntimeError(
            f"unexpected Sage / SymPy versions: {version} / {sympy.__version__}"
        )
    relative = Path("symbolic/integration/external.py")
    path = next(
        (
            Path(root) / relative
            for root in sage.__path__
            if (Path(root) / relative).is_file()
        ),
        None,
    )
    if path is None:
        raise RuntimeError(f"Sage doctest input not installed: {relative}")
    with tempfile.TemporaryDirectory(prefix="bela-sage-") as state:
        sys.argv = [
            "sage.doctest",
            "-p",
            "1",
            "-T",
            "40",
            "--random-seed=23",
            "--optional=sage,sympy,sage.symbolic",
            "--show-skipped",
            "--stats_path",
            str(Path(state) / "stats.json"),
            str(path),
        ]
        runpy.run_module("sage.doctest", run_name="__main__", alter_sys=True)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--python", help="Sage Python executable or launcher (default: sage -python)"
    )
    parser.add_argument(
        "--python-arg",
        action="append",
        default=[],
        help="repeat to pass arguments to a custom launcher",
    )
    parser.add_argument(
        "--timeout", type=float, default=30, help="seconds per isolated case"
    )
    parser.add_argument(
        "--report", type=Path, default=Path("target/sage-compat/report.json")
    )
    parser.add_argument(
        "--lane", choices=LANES, action="append", help="repeat to select lanes"
    )
    parser.add_argument(
        "--case", choices=PROBES, action="append", help="repeat to select cases"
    )
    parser.add_argument("--child", nargs=2, help=argparse.SUPPRESS)
    parser.add_argument(
        "--sage-doctest",
        choices=("real-sympy", "sympy_bela"),
        help="run native doctests from inside the pinned Sage Python",
    )
    args = parser.parse_args(argv)
    if args.sage_doctest:
        sage_doctest(args.sage_doctest)
        return 0
    if args.child:
        print(MARKER + json.dumps(child(*args.child)), flush=True)
        return 0
    if not math.isfinite(args.timeout) or args.timeout <= 0:
        parser.error("--timeout must be positive")
    command = [args.python, *args.python_arg] if args.python else ["sage", "-python"]
    if args.python_arg and not args.python:
        parser.error("--python-arg requires --python")
    args.report.parent.mkdir(parents=True, exist_ok=True)
    results = []
    for lane in dict.fromkeys(args.lane or LANES):
        for case in dict.fromkeys(args.case or PROBES):
            result = run_probe(command, lane, case, args.timeout)
            results.append(result)
            report = {
                "schema": 1,
                "sage": SAGE_VERSION,
                "sympy": SYMPY_VERSION,
                "results": results,
                "summary": summarize(results),
                "comparison_to_real_sympy": compare(results),
            }
            temp = args.report.with_suffix(args.report.suffix + ".tmp")
            temp.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
            temp.replace(args.report)
            print(
                f"{lane:14} {case:26} {result['status']:4} {result['wall_seconds']:.3f}s",
                flush=True,
            )
    print(json.dumps(summarize(results), indent=2))
    return int(any(row["status"] == "fail" for row in results))


if __name__ == "__main__":
    raise SystemExit(main())
