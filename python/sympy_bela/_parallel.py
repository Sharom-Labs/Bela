"""How many threads bela's parallel regions may use (experimental).

Thin glue over the shared operations (``crates/bela-native-misc/src/ops/parallel.rs``):
``set_num_threads`` sets the process-wide size and, used as a context
manager, applies it to the current thread only for the ``with`` block.
The default is 1 (or ``BELA_THREADS``). The process registers fork
handlers, and a ``multiprocessing`` child counts as a pool worker.
"""

import opcode as _opcode
import os as _os
import sys as _sys

import sympy_bela._sympy_bela as _r

_module = _sys.modules[__name__]
_par_set_threads = _r._native_function("_par_set_threads", _module)
get_num_threads = _r._native_function("get_num_threads", _module)
_par_set_thread_override = _r._native_function("_par_set_thread_override", _module)
_par_regions_run = _r._native_function("_par_regions_run", _module)
_par_before_fork = _r._native_function("_par_before_fork", _module)
_par_after_fork_in_child = _r._native_function("_par_after_fork_in_child", _module)
_par_mark_worker_process = _r._native_function("_par_mark_worker_process", _module)
_par_interrupt = _r._native_function("_par_interrupt", _module)


_CACHE = _opcode.opmap["CACHE"]
# What follows the call in ``with set_num_threads(n):`` (and ``async with``):
# BEFORE_WITH up to Python 3.13, then COPY 1 and LOAD_SPECIAL from 3.14.
_ENTERS = {_opcode.opmap.get(name) for name in ("BEFORE_WITH", "BEFORE_ASYNC_WITH")} - {None}
_COPY_THEN_LOAD_SPECIAL = (_opcode.opmap.get("COPY"), _opcode.opmap.get("LOAD_SPECIAL"))


def _opens_with_block():
    """Whether the ``set_num_threads(...)`` call being constructed is the
    context expression of a ``with`` statement: whether the caller's next
    instruction enters its result. Python gives ``__init__`` no other way to
    tell the plain call from the ``with`` form."""
    try:
        frame = _sys._getframe(2)
    except (AttributeError, ValueError):
        return False
    code = frame.f_code.co_code
    i = frame.f_lasti + 2
    while i < len(code) and code[i] == _CACHE:
        i += 2
    nxt = code[i : i + 4 : 2]
    return bool(nxt) and (nxt[0] in _ENTERS or tuple(nxt) == _COPY_THEN_LOAD_SPECIAL)


class set_num_threads:
    """Set how many threads bela's parallel regions may use (``None`` or
    0: the default, 1 unless ``BELA_THREADS`` is set). Experimental.

    ``set_num_threads(4)`` changes the process-wide size;
    ``with set_num_threads(4): ...`` changes it for the current thread
    only, for the duration of the block.
    """

    __slots__ = ("_n", "_override", "_previous")

    def __init__(self, n=None):
        self._n = n
        self._override = None
        # The ``with`` form never touches the process-wide size, not even
        # until ``__enter__``: another thread could start a region then.
        self._previous = None if _opens_with_block() else _par_set_threads(n)

    def __enter__(self):
        # The block's size applies to this thread only.
        if self._previous is None:
            # 0: the default size (None would follow the process-wide one).
            self._override = _par_set_thread_override(0 if self._n is None else self._n)
        else:
            # Constructed apart from the ``with`` statement: undo the
            # process-wide change of the plain call.
            n = _par_set_threads(self._previous)
            self._override = _par_set_thread_override(n)
        return self

    def __exit__(self, *exc):
        _par_set_thread_override(self._override)
        return False

    def __repr__(self):
        return f"set_num_threads({get_num_threads()})"


if hasattr(_os, "register_at_fork"):
    _os.register_at_fork(
        before=_par_before_fork, after_in_child=_par_after_fork_in_child
    )

_mp = _sys.modules.get("multiprocessing")
if _mp is not None and _mp.parent_process() is not None:
    _par_mark_worker_process()
del _mp
