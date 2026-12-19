"""SymPy's ``sympy.utilities.timeutils``: timing helpers (Python
plumbing around ``timeit``)."""

import math
import os as _os
import timeit

_scales = [1e0, 1e3, 1e6, 1e9]
_units = ["s", "ms", "\N{GREEK SMALL LETTER MU}s", "ns"]


def timed(func, setup="pass", limit=None):
    """``(number, time, scaled time, unit)``: the best of three runs of
    ``func``, each repeated ``number`` times (grown tenfold until a run
    takes 0.2 s or ``limit`` is reached)."""
    timer = timeit.Timer(func, setup=setup)
    repeat, number = 3, 1
    for _ in range(1, 10):
        if timer.timeit(number) >= 0.2 or (limit is not None and number >= limit):
            break
        number *= 10
    time = min(timer.repeat(repeat, number)) / number
    order = min(-int(math.floor(math.log10(time)) // 3), 3) if time > 0.0 else 3
    return (number, time, time * _scales[order], _units[order])


_do_timings = {x.strip() for x in _os.getenv("SYMPY_TIMINGS", "").split(",")}
_timestack = None


def _print_timestack(stack, level=1):
    print("-" * level, f"{stack[2]:.2f} {stack[0]}{stack[3]}")
    for s in stack[1]:
        _print_timestack(s, level + 1)


def timethis(name):
    """With ``name`` in ``$SYMPY_TIMINGS``, print the time of each call
    (nested calls indented)."""

    def decorator(func):
        if name not in _do_timings:
            return func

        def wrapper(*args, **kwargs):
            from time import time

            global _timestack
            outer = _timestack
            _timestack = [func.func_name, [], 0, args]
            t1 = time()
            r = func(*args, **kwargs)
            _timestack[2] = time() - t1
            if outer is not None:
                outer[1].append(_timestack)
                _timestack = outer
            else:
                _print_timestack(_timestack)
                _timestack = None
            return r

        return wrapper

    return decorator
