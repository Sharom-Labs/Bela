"""SymPy's ``sympy.utilities.magic``: ``pollute`` (Python plumbing)."""

import inspect as _inspect


def pollute(names, objects):
    """Bind ``names`` to ``objects`` in the globals of the caller's
    caller."""
    caller = _inspect.currentframe().f_back
    frame = caller.f_back if caller is not None else None
    try:
        if frame is not None:
            frame.f_globals.update(zip(names, objects))
    finally:
        del caller, frame
