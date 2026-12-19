"""Last forkserver preload: bela, which every guard file child imports first.

Each child used to import bela itself (~70ms) right after the fork, with
the same modules loaded, hash seed and thread limits, so the import made the
same state in every child. Importing it once here leaves each child exactly
that state, still in its own forked process: nothing a file does reaches
another file. The SymPy/runner heap is frozen first, as each child froze it
before; bela's objects stay under normal cyclic GC. Per-process randomness
is reseeded after the fork (``reseed``).

``SAFE`` is False (and the server must not be used with bela) when the
import failed or left more than one native thread: forking a multithreaded
process is unsafe.
"""

import gc
import os
import random
import subprocess
import sys

ERROR = None


def native_threads():
    """This process's native thread count (None when unknown)."""
    if os.path.isdir("/proc/self/task"):
        return len(os.listdir("/proc/self/task"))
    if sys.platform == "darwin":
        out = subprocess.run(
            ["ps", "-M", "-p", str(os.getpid())],
            capture_output=True,
            text=True,
            check=False,
            encoding="utf-8",
        ).stdout
        return max(0, len(out.splitlines()) - 1) or None
    return None


def reseed():
    """Seed each ``random.Random`` held by a bela module from the OS, as
    a fresh import would (``Random()``); the global ``random`` module
    reseeds itself after a fork."""
    for name, module in list(sys.modules.items()):
        if module is None or not (name == "sympy_bela" or name.startswith("sympy_bela.")):
            continue
        for value in list(vars(module).values()):
            if isinstance(value, random.Random):
                value.seed()


gc.freeze()
_saved = dict(os.environ)
try:
    import slots  # on sys.path via the preloaded runner

    # The children's thread limits, in case an import reads them.
    os.environ.update(slots.limit_threads({}))
    import sympy_bela.sympy  # noqa: F401 - preload the dialect

except Exception as error:  # noqa: BLE001
    ERROR = f"{type(error).__name__}: {error}"
finally:
    os.environ.clear()
    os.environ.update(_saved)

THREADS = native_threads()
SAFE = ERROR is None and THREADS == 1
