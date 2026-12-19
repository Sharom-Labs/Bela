# /// script
# requires-python = ">=3.12"
# ///
"""Run nextest with the CPU grant supplied by just/slots.py, not host CPU count."""

import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from just.runtime._rust_test_owners import configure


def main(args: list[str] | None = None) -> int:
    # A request for four slots can receive a smaller fair-share grant. Nextest
    # doesn't use RUST_TEST_THREADS, so pass the actual grant explicitly.
    threads = int(os.environ["BELA_SLOTS"])
    if threads < 1:
        raise ValueError("nextest requires a positive CPU-slot grant")
    command, env = configure(
        ["cargo", "nextest", "run"]
        + (list(args) if args else ["--workspace"])
        + ["--no-fail-fast", "--test-threads", str(threads)]
    )
    return subprocess.call(command, env=env)


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
