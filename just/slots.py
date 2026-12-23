"""Local job budgeting for the public source checkout."""

import os
import subprocess
import sys
from contextlib import contextmanager

TOTAL = max(1, min(os.cpu_count() or 1, 4))
THREAD_LIMITS = (
    "OMP_NUM_THREADS",
    "OMP_THREAD_LIMIT",
    "OPENBLAS_NUM_THREADS",
    "MKL_NUM_THREADS",
    "BLIS_NUM_THREADS",
    "VECLIB_MAXIMUM_THREADS",
    "NUMEXPR_NUM_THREADS",
    "NUMBA_NUM_THREADS",
    "RAYON_NUM_THREADS",
    "BELA_THREADS",
)


def limit_threads(env):
    return dict(env, **dict.fromkeys(THREAD_LIMITS, "1"))


def environment(jobs, env=None):
    env = (os.environ if env is None else env).copy()
    env.setdefault("CARGO_BUILD_JOBS", str(jobs))
    env.setdefault("RUST_TEST_THREADS", str(jobs))
    return env


def current_capacity():
    # The public checkout has no machine-wide worker pool to resize.
    return None


class _Unit:
    def release(self):
        pass


def take_unit():
    return _Unit()


@contextmanager
def unit():
    # Each caller already starts at most `allot`'s number of threads.
    yield


def ceiling(jobs):
    return jobs


@contextmanager
def allot(want=None, label="work", **_):
    yield max(1, min(want or TOTAL, TOTAL))


@contextmanager
def build_allot(want=None, label="build", **kwargs):
    with allot(want, label, **kwargs) as jobs:
        yield jobs, 0.0


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("-n", type=int, default=1)
    parser.add_argument("--build", action="store_true")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    sys.exit(subprocess.call(command, env=environment(args.n)))
