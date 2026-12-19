import sys

from ._legacy import FUZZING, cases, load


def adapt(backend):
    if backend == "dialect":
        # This historical worker already implements the JSONL protocol.
        sys.argv = [str(FUZZING / "assumption_hunt/run.py"), "--worker", "dialect"]
        load("assumption").main()
        raise SystemExit(0)
    return cases("assumption", installed=True)
