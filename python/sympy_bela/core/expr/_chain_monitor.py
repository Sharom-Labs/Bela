"""CPython 3.12+ frame-local watch for in-flight comparison chains."""

import dis
import sys
from threading import RLock, local

_monitor = sys.monitoring
_events = _monitor.events
_yield = dis.opmap["YIELD_VALUE"]
_lock = RLock()
_frames = {}
_codes = {}
_thread = local()
_tool = None


def _probe():
    # Monitoring and legacy tracing callbacks run with monitoring suppressed
    # for the duration of the callback. A debugger evaluating Python from such
    # a callback must not get an unmonitored truth bypass.
    return None


def _instruction(code, offset):
    if code is _probe.__code__:
        _thread.observed = True
        return
    frame = sys._getframe(1)
    if (handoff := get(frame)) is not None:
        if handoff.interrupted:
            clear(frame)
            if handoff.start <= offset <= handoff.next_offset:
                raise TypeError(handoff.interrupted_message)
        elif (
            not handoff.start <= offset <= handoff.next_offset
            or code.co_code[offset] == _yield
        ):
            clear(frame)
            raise TypeError(handoff.missing_message)


def _exception(code, offset, exc):
    if (handoff := get(sys._getframe(1))) is not None:
        handoff.interrupted = True


def _unwind(code, offset, exc):
    clear(sys._getframe(1))


def _claim_tool():
    # Leave the predefined debugger, coverage, profiler and optimizer IDs to
    # their intended owners. Claim atomically in case another tool races us.
    for tool in (3, 4):
        try:
            _monitor.use_tool_id(tool, "bela chained comparisons")
        except ValueError:
            continue
        for event, callback in (
            (_events.INSTRUCTION, _instruction),
            (_events.RAISE, _exception),
            (_events.PY_UNWIND, _unwind),
        ):
            _monitor.register_callback(tool, event, callback)
        _monitor.set_local_events(tool, _probe.__code__, _events.INSTRUCTION)
        return tool
    return None


def get(frame):
    with _lock:
        return _frames.get(frame)


def arm(frame, handoff):
    global _tool
    with _lock:
        if _tool is None:
            _tool = _claim_tool()
        if _tool is None:
            return False
        _thread.observed = False
        _probe()
        if not _thread.observed:
            return False
        code = frame.f_code
        # Distinct code objects may compare equal; monitoring marks their
        # identities. The pending frame keeps its code alive until clear().
        key = id(code)
        # RAISE and PY_UNWIND cannot be enabled locally, and are only
        # subscribed while there is an in-flight chain. Instructions run
        # only for the code objects with a pending handoff.
        if not _frames:
            _monitor.set_events(_tool, _events.RAISE | _events.PY_UNWIND)
        if key not in _codes:
            _monitor.set_local_events(_tool, code, _events.INSTRUCTION)
        _codes[key] = _codes.get(key, 0) + 1
        _frames[frame] = handoff
        return True


def clear(frame):
    with _lock:
        if _frames.pop(frame, None) is None:
            return
        code = frame.f_code
        key = id(code)
        _codes[key] -= 1
        if not _codes[key]:
            del _codes[key]
            _monitor.set_local_events(_tool, code, 0)
        if not _frames:
            _monitor.set_events(_tool, 0)
