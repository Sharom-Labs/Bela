# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""Re-measure the essential part of audit16 with separate deadline/exit counts."""

import argparse
import json
import queue
import sys
from collections import Counter
from pathlib import Path
from time import monotonic

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from just.fuzzing.audit16_hunt.cases import generate
from just.fuzzing.hunt_guard.import_rows import dumps
from just.fuzzing.hunt_guard.replay import Worker


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("output", type=Path)
    args = ap.parse_args()
    counts = Counter()
    with args.output.open("w", encoding="utf-8") as file:
        for backend in ("native", "dialect", "reference"):
            worker = None
            try:
                for case in generate():
                    if case["op"] not in ("series", "nseries", "limit"):
                        continue
                    if worker is None:
                        worker = Worker("audit17", backend, 20)
                    try:
                        got = worker.replay({"case": case}, monotonic() + 5)
                    except (queue.Empty, EOFError, BrokenPipeError) as exc:
                        got = {
                            "status": "timeout"
                            if isinstance(exc, queue.Empty)
                            else "exit"
                        }
                        worker.close()
                        worker = None
                    counts[backend, got["status"]] += 1
                    file.write(dumps(dict(backend=backend, case=case, **got)) + "\n")
                    file.flush()
            finally:
                if worker is not None:
                    worker.close()
    print(json.dumps({f"{b}:{s}": n for (b, s), n in sorted(counts.items())}))


if __name__ == "__main__":
    main()
