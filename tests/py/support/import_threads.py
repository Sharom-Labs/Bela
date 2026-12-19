"""Many threads trigger the deferred part of ``import sympy_bela`` at once, each
by its own route (sympy_bela._deferred); prints a JSON report.

    python import_threads.py threads SEED   # 16 threads released together
    python import_threads.py eager SEED     # the same work, loaded at once

Every thread records what it got (object identities and checked results);
the report holds their agreement, any errors, and a digest of the global
state after (``import_fingerprint``), which must equal the eager run's.
"""

from __future__ import annotations

import hashlib
import json
import random
import sys
import threading
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

THREADS = 16


def _sympy_bela():
    return sys.modules["sympy_bela"]


def _core():
    return sys.modules["sympy_bela.core"]


# Each route triggers the first load differently (or, for the core's own
# names, not at all).
def _attribute():
    _sympy_bela().sympy.solve  # noqa: B018


def _submodule():
    import sympy_bela.sympy.solvers  # noqa: F401


def _deep_submodule():
    import sympy_bela.sympy.solvers.solveset  # noqa: F401


def _core_name():
    from sympy_bela.core.add import Add

    assert Add is _core().Add


def _core_submodule():
    import sympy_bela.core.assumptions  # noqa: F401


def _engine_class():
    core = _core()
    assert type(core.E ** core.Symbol("x")).__name__ == "exp"


def _function():
    s = _sympy_bela().sympy
    assert type(s.exp(s.Symbol("x"))).__name__ == "exp"


def _singleton():
    assert str(_core().S.Reals) == "Reals"


def _package_singleton():
    assert str(_sympy_bela().sympy.S.Reals) == "Reals"


def _dir():
    dir(_sympy_bela().sympy)


def _core_dir():
    dir(_core())


def _star():
    exec("from sympy_bela.sympy import *", {})  # noqa: S102 - the star import itself


ROUTES = [
    _attribute,
    _submodule,
    _deep_submodule,
    _core_name,
    _core_submodule,
    _engine_class,
    _function,
    _singleton,
    _package_singleton,
    _dir,
    _core_dir,
    _star,
]


def _observe() -> list:
    """What a thread sees once its route returned: identities of objects
    from across the package, and results that need all of it."""
    s = _sympy_bela().sympy
    x = s.Symbol("x")
    assert str(s.solve(x**2 - 1, x)) == "[-1, 1]"
    assert type(s.exp(x)).__name__ == "exp"
    assert str(s.latex(s.sin(x) / 2)) == r"\frac{\sin{\left(x \right)}}{2}"
    assert len(s.__all__) > 900
    assert all(hasattr(s, n) for n in s.__all__)
    return [
        id(s.solve),
        id(s.S.Reals),
        id(type(s.exp(x))),
        id(s.Matrix),
        id(sys.modules["sympy_bela.solvers.solveset"]),
        # Check the already-bound module without taking a snapshot of
        # sys.modules during importlib's pop/reinsert of a reused module.
        id(vars(_core())["assumptions"]),
        id(s.__all__),
        len(s.__all__),
    ]


def main(mode: str, seed: int) -> dict:
    rng = random.Random(seed)
    routes = [ROUTES[(i + seed) % len(ROUTES)] for i in range(THREADS)]
    rng.shuffle(routes)
    import sympy_bela  # noqa: F401 - deferring the rest

    if mode == "eager":
        sys.modules["sympy_bela._deferred"].load()
    seen, errors = [None] * THREADS, []
    barrier = threading.Barrier(THREADS)

    def run(i):
        try:
            barrier.wait()
            routes[i]()
            # Every route but the core's own names needs the whole package:
            # it must be loaded by the time the route returns.
            if routes[i] is not _core_name:
                state = sys.modules["sympy_bela._deferred"]._state
                assert state == "loaded", f"{routes[i].__name__} saw {state}"
            seen[i] = _observe()
        except BaseException as e:  # noqa: BLE001 - reported
            errors.append(f"{routes[i].__name__}: {type(e).__name__}: {e}")

    if mode == "eager":
        for i in range(THREADS):  # the same work, one thread at a time
            barrier = threading.Barrier(1)
            run(i)
    else:
        threads = [threading.Thread(target=run, args=(i,)) for i in range(THREADS)]
        for t in threads:
            t.start()
        for t in threads:
            t.join()
    from import_fingerprint import fingerprint

    exec("from sympy_bela.sympy import *", {})  # noqa: S102 - as import_fingerprint does
    state = json.dumps(fingerprint(), sort_keys=True).encode()
    return {
        "errors": errors,
        "agree": len({json.dumps(s) for s in seen}) == 1 and None not in seen,
        "state": hashlib.sha256(state).hexdigest(),
    }


if __name__ == "__main__":
    json.dump(main(sys.argv[1], int(sys.argv[2])), sys.stdout)
