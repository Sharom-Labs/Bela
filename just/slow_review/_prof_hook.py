"""A cProfile profiler that still writes its stats when the work runs long.

SymPy is pure Python, so SIGALRM is handled between bytecodes: after
SLOW_REVIEW_PROFILE_BUDGET seconds (default 90) the handler stops the
profiler, writes the stats and exits, so an item SymPy cannot finish still
gets a profile of where its time goes.
"""

import cProfile
import os
import signal


def make(path):
    profiler = cProfile.Profile()
    budget = int(os.environ.get("SLOW_REVIEW_PROFILE_BUDGET", "90"))
    if hasattr(signal, "SIGALRM") and budget > 0:
        def expire(*_):
            profiler.disable()
            profiler.dump_stats(path)
            os._exit(3)

        signal.signal(signal.SIGALRM, expire)
        signal.alarm(budget)
    return profiler
