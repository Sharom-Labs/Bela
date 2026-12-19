# /// script
# requires-python = ">=3.12"
# ///
"""Ask a running bela/SymPy Python process to print its current stack.

    uv run just/runtime/stack_dump.py PID

Sends SIGUSR1. Processes that registered the handler
(`faulthandler.register(signal.SIGUSR1, all_threads=True)`; every workload in
examples/workloads/ and every bench/kerr_simplify.py case does) print every
thread's stack to their own stderr and keep running. A process without the
handler would be killed by the signal, so this checks the command line first
unless --force. No root needed. On Windows there is no SIGUSR1: use
`just spy PID` (py-spy) instead. See docs/notes/profiling.md.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import os
import signal
import subprocess

KNOWN = ("examples/workloads/", "kerr_simplify", "faulthandler")


def command_line(pid: int) -> str:
    out = subprocess.run(
        ["ps", "-o", "command=", "-p", str(pid)],
        capture_output=True,
        text=True,
        check=False,
        encoding="utf-8",
    )
    return out.stdout.strip()


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("pid", type=int)
    p.add_argument(
        "--force",
        action="store_true",
        help="signal even if the process doesn't look like one with the handler",
    )
    args = p.parse_args()
    if not hasattr(signal, "SIGUSR1"):
        sys.exit("no SIGUSR1 on this platform: use `just spy PID` (py-spy)")
    cmd = command_line(args.pid)
    if not cmd:
        sys.exit(f"no process {args.pid}")
    if not args.force and not any(k in cmd for k in KNOWN):
        sys.exit(
            f"{args.pid} ({cmd[:80]}) may not handle SIGUSR1, which would kill it; "
            "use --force if it registered faulthandler"
        )
    os.kill(args.pid, signal.SIGUSR1)
    print(f"sent SIGUSR1 to {args.pid}: its stack is on that process's stderr")
    return 0


if __name__ == "__main__":
    sys.exit(main())
