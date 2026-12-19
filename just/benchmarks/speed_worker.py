"""A fresh release-timing interpreter; emits one JSONL event per measurement."""

import argparse
import importlib
import importlib.abc
import importlib.metadata
import json
import os
import platform
import random
import signal
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from just.benchmarks import speed_counters, speed_math

PACKAGE = "sympy_bela"
CONFIGS = ("sympy-python", "sympy-flint", "dialect-rust", "dialect-flint")


class WithoutPythonFlint(importlib.abc.MetaPathFinder):
    def find_spec(self, fullname, path=None, target=None):
        if fullname == "flint" or fullname.startswith("flint."):
            raise ModuleNotFoundError(
                "python-flint is disabled in this timing configuration", name=fullname
            )


def send(**event):
    print("SPEED " + json.dumps(event, sort_keys=True), flush=True)


def activate(config, wheel):
    if config == "sympy-python":
        if "flint" in sys.modules:
            raise RuntimeError(
                "python-flint was already loaded before the no-FLINT configuration"
            )
        sys.meta_path.insert(0, WithoutPythonFlint())
    request = "flint" if config == "sympy-flint" else "python"
    os.environ["SYMPY_GROUND_TYPES"] = request
    real = config.startswith("sympy-")
    mod = importlib.import_module("sympy" if real else f"{PACKAGE}.sympy")
    meta = {
        "config": config,
        "module": str(Path(mod.__file__).resolve()),
        "version": mod.__version__,
        "python": platform.python_version(),
        "executable": sys.executable,
    }
    if real:
        from sympy.external.gmpy import GROUND_TYPES

        if GROUND_TYPES != request:
            raise RuntimeError(
                f"expected SymPy {request} ground types, got {GROUND_TYPES}"
            )
        meta["ground_types"] = GROUND_TYPES
        if request == "flint":
            import flint

            meta.update(
                python_flint=flint.__version__,
                flint=getattr(flint, "__FLINT_VERSION__", None),
            )
    else:
        if not Path(meta["module"]).is_relative_to(Path(wheel["root"]).resolve()):
            raise RuntimeError("dialect was not imported from the selected wheel")
        # The controller verifies the linked feature and archive digest.
        expected = config == "dialect-flint"
        if wheel["flint"] != expected:
            raise RuntimeError(f"wrong compiled FLINT variant for {config}")
        meta.update(wheel)
    return mod, meta


class BudgetExpired(BaseException):
    """A timeout is an outcome even if the algorithm handles ordinary errors."""


def alarm(*_):
    raise BudgetExpired("operation exceeded its time limit")


def measured(read, op):
    started = speed_counters.stamp(read)
    answer = op()
    return answer, speed_counters.delta(started, read)


def row_samples(row, mod, config, repeat, warm, timeout, read):
    if hasattr(signal, "SIGALRM"):
        signal.signal(signal.SIGALRM, alarm)
        signal.alarm(timeout)
    key = row["id"]
    try:
        # Clear algorithm results outside the clock for each cold invocation;
        # constructing typed inputs before the operation remains untimed.
        clear = importlib.import_module(f"{mod.__name__}.core.cache").clear_cache
        clear()
        op, args, kwargs = speed_math.operation(mod, row)
        call = lambda: op(*args, **kwargs)
        answer, cold = measured(read, call)
        kind, output = speed_math.classify(mod, answer)
        send(
            event="sample",
            config=config,
            repeat=repeat,
            corpus=row["corpus"],
            id=key,
            phase="cold",
            call=0,
            kind=kind,
            output=output,
            **cold,
        )
        for i in range(warm):
            ans, sample = measured(read, call)
            out_kind, out = speed_math.classify(mod, ans)
            send(
                event="sample",
                config=config,
                repeat=repeat,
                corpus=row["corpus"],
                id=key,
                phase="warm",
                call=i,
                kind=out_kind,
                output=out,
                **sample,
            )
        clear()

        def end_to_end():
            f, a, kw = speed_math.operation(mod, row)
            return speed_math.classify(mod, f(*a, **kw))

        (out_kind, out), total = measured(read, end_to_end)
        send(
            event="sample",
            config=config,
            repeat=repeat,
            corpus=row["corpus"],
            id=key,
            phase="end_to_end",
            call=0,
            kind=out_kind,
            output=out,
            **total,
        )
    except (Exception, BudgetExpired) as exc:  # noqa: BLE001 - record arbitrary engine failures as outcomes
        send(
            event="failure",
            config=config,
            repeat=repeat,
            corpus=row["corpus"],
            id=key,
            kind="timeout" if isinstance(exc, BudgetExpired) else "error",
            reason=f"{type(exc).__name__}: {str(exc)[:400]}",
        )
    finally:
        if hasattr(signal, "SIGALRM"):
            signal.alarm(0)


def guard_samples(command, config, repeat, read):
    from bench.sympy_suite import child

    file, selected = command["file"], command["tests"]
    elapsed = {}

    def measure(name, execute, test, test_module):
        before = speed_counters.stamp(read)
        try:
            execute(test, test_module)
        finally:
            elapsed[name] = speed_counters.delta(before, read)

    # The guard child emits its ordinary RESULTS, including imports, xfails,
    # timeouts and per-test outcomes. The controller joins them to these deltas.
    child(
        file,
        only=selected,
        engine="sympy" if config.startswith("sympy-") else PACKAGE,
        measure=measure,
    )
    for name, sample in elapsed.items():
        send(
            event="sample",
            config=config,
            repeat=repeat,
            corpus="sympy-suite",
            id=f"{file}::{name}",
            phase="cold",
            call=0,
            **sample,
        )


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("config", choices=CONFIGS)
    p.add_argument("repeat", type=int)
    p.add_argument("warm", type=int)
    p.add_argument("timeout", type=int)
    args = p.parse_args()
    request = json.load(sys.stdin)
    read = speed_counters.reader()
    start = speed_counters.stamp(read)
    mod, meta = activate(args.config, request.get("wheel"))
    seconds = speed_counters.delta(start, read)
    send(event="startup", repeat=args.repeat, **meta, **seconds)
    if "file" in request:
        # The shared guard harness sets its per-test alarm and per-test
        # state isolation. Guard assertions are not corpus oracle checks.
        os.environ["SYMPY_SUITE_TIMEOUT"] = str(args.timeout)
        os.environ["SYMPY_SUITE_SLOW"] = "1"
        guard_samples(request, args.config, args.repeat, read)
    else:
        random.seed(260112)
        for row in request["rows"]:
            row_samples(
                row, mod, args.config, args.repeat, args.warm, args.timeout, read
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
