"""SymPy's ``sympy.utilities.magic``: ``pollute`` (Python plumbing)."""

import inspect as _inspect


def pollute(names, objects):
    """Bind ``names`` to ``objects`` in the globals of the caller's
    caller."""
    frame = _inspect.currentframe().f_back.f_back
    try:
        frame.f_globals.update(zip(names, objects))
    finally:
        del frame
