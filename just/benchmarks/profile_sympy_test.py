# /// script
# requires-python = ">=3.12"
# ///
"""Profile one upstream test executing on bela, including failures.

    just profile-sympy-test solvers/tests/test_solvers.py test_high_order_multivariate

Writes cProfile data and child output under target/profiles/. Python profiles
identify expensive native calls, not time inside individual Rust functions.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import os
import platform
import pstats
import subprocess
import time

import slots
from just.runtime.portable import kill_tree

ROOT = Path(__file__).resolve().parents[2]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("file")
    parser.add_argument("test")
    parser.add_argument(
        "--native-sample",
        type=int,
        default=0,
        metavar="SECONDS",
        help="also sample native stacks on macOS",
    )
    parser.add_argument(
        "--repeat",
        type=int,
        default=1,
        help="invocations in one process (includes the first, cold invocation)",
    )
    args = parser.parse_args()
    if args.repeat < 1:
        parser.error("--repeat must be positive")
    if args.native_sample and (platform.system() != "Darwin" or args.native_sample < 1):
        parser.error("--native-sample requires macOS and a positive duration")
    if not args.test.startswith("test_") or not args.test.isidentifier():
        parser.error("test must be a test function name")
    output = ROOT / "target" / "profiles"
    output.mkdir(parents=True, exist_ok=True)
    profile = output / f"{args.test}.prof"
    profile.unlink(missing_ok=True)
    python = (
        ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    )
    cmd = [
        str(python),
        "-m",
        "cProfile",
        "-o",
        str(profile),
        str(ROOT / "bench" / "sympy_suite.py"),
        "--child",
        args.file,
        "--only",
        args.test,
    ]
    if args.repeat > 1:
        # The matched runner already propagates every assertion/exception
        # through the ordinary suite and emits the same RESULTS record.
        # Repeat in-process so fast native operations remain alive to sample.
        cmd[5:] = [
            str(ROOT / "just" / "benchmarks/bench_sympy_test.py"),
            args.file,
            args.test,
            "--child",
            "sympy_bela",
            "--warm",
            str(args.repeat - 1),
        ]
    start = time.perf_counter()
    with (
        slots.allot(1, "profile-sympy-test"),
        subprocess.Popen(
            cmd,
            cwd=ROOT,
            env=dict(os.environ, PYTHONHASHSEED="0", SYMPY_SUITE_SLOW="1"),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
        ) as child,
    ):
        try:
            if args.native_sample:
                time.sleep(1)  # let Python finish importing before sampling
                sample = output / f"{args.test}.sample.txt"
                sampling = subprocess.run(
                    [
                        "sample",
                        str(child.pid),
                        str(args.native_sample),
                        "1",
                        "-file",
                        str(sample),
                    ],
                    capture_output=True,
                    text=True,
                    check=False,
                    timeout=args.native_sample + 30,
                    encoding="utf-8",
                )
                print(f"Native sample: {sample.relative_to(ROOT)}")
                if sampling.returncode:
                    print(f"Native sampling failed: {sampling.stderr}")
            stdout, stderr = child.communicate(timeout=600)
        except BaseException:
            kill_tree(child)
            child.communicate()
            raise
        result = subprocess.CompletedProcess(cmd, child.returncode, stdout, stderr)
    (output / f"{args.test}.log").write_text(
        result.stdout + result.stderr, encoding="utf-8", newline="\n"
    )
    print(f"Profile wall time: {time.perf_counter() - start:.3f}s")
    print(f"Profile: {profile.relative_to(ROOT)}")
    if profile.exists():
        pstats.Stats(str(profile)).strip_dirs().sort_stats("cumulative").print_stats(30)
    lines = [line for line in result.stdout.splitlines() if line.startswith("RESULTS ")]
    outcomes = json.loads(lines[-1][8:]) if lines else {}
    print(f"Outcome: {outcomes.get(args.test, result.stderr or 'no result')}")
    sys.exit(0 if result.returncode == 0 and outcomes.get(args.test) == "pass" else 1)


if __name__ == "__main__":
    main()
