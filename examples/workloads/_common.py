"""Shared driver for the real-world workloads: backend choice, timing and a
result fingerprint, so the same script can run on SymPy and on bela and the
outputs be compared."""

from __future__ import annotations

import argparse
import faulthandler
import hashlib
import importlib
import json
import signal
import sys
import time

# `kill -USR1 <pid>` prints every thread's current stack to stderr without
# stopping the run (no root needed, unlike py-spy on macOS).
if hasattr(signal, "SIGUSR1"):
    faulthandler.register(signal.SIGUSR1, all_threads=True)


def parse(
    description: str, size_help: str, default_size, backends=("sympy_bela", "sympy")
) -> argparse.Namespace:
    p = argparse.ArgumentParser(description=description)
    p.add_argument(
        "--backend",
        choices=backends,
        default="sympy_bela",
        help="library to run on (default sympy_bela)",
    )
    p.add_argument("--size", default=default_size, help=size_help)
    p.add_argument("--json", action="store_true", help="print one JSON line")
    return p.parse_args()


def module(backend: str, path: str = ""):
    """``backend`` (or its submodule ``path``, e.g. ``physics.mechanics``)."""
    root = "sympy_bela.sympy" if backend == "sympy_bela" else backend
    return importlib.import_module(f"{root}.{path}" if path else root)


class Timer:
    """Named phase timings."""

    def __init__(self):
        self.phases: dict[str, float] = {}

    def __call__(self, name: str):
        timer = self

        class Phase:
            def __enter__(self):
                self.start = time.perf_counter()

            def __exit__(self, *exc):
                timer.phases[name] = time.perf_counter() - self.start
                # Progress on stderr as each phase ends, for long runs.
                print(
                    f"[{name}: {timer.phases[name]:.3f} s]",
                    file=sys.stderr,
                    flush=True,
                )

        return Phase()


def fingerprint(*results) -> str:
    """A short hash of the results' printed forms, equal across backends when
    the results print identically."""
    text = "\n".join(str(r) for r in results)
    return hashlib.sha256(text.encode()).hexdigest()[:16]


def report(args, timer: Timer, results, **extra) -> None:
    total = sum(timer.phases.values())
    record = {
        "backend": args.backend,
        "size": args.size,
        "total_s": round(total, 7),
        "phases_s": {k: round(v, 7) for k, v in timer.phases.items()},
        "fingerprint": fingerprint(*results),
        **extra,
    }
    if args.json:
        print(json.dumps(record))
        return
    print(f"{sys.argv[0]} on {args.backend}, size {args.size}")
    for name, seconds in timer.phases.items():
        print(f"  {name:<24} {seconds:9.3f} s")
    print(f"  {'total':<24} {total:9.3f} s")
    for key, value in extra.items():
        print(f"  {key}: {value}")
    print(f"  fingerprint {record['fingerprint']}")
