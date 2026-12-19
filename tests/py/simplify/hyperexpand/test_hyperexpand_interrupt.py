"""devise_plan's shift loop never ends for a Float parameter whose bucket
origin is an Integer (SymPy 1.13+: ``Float(3.0) != 3``), in SymPy as in
bela. SymPy can be interrupted there; so must the native loop, which
runs the host's signal handlers once per shift."""

import signal
import threading
import time

import pytest
import sympy_bela.sympy as sympy_bela


@pytest.mark.skipif(
    not hasattr(signal, "setitimer")
    or threading.current_thread() is not threading.main_thread(),
    reason="needs SIGALRM on the main thread",
)
def test_endless_devise_plan_is_interruptible():
    class Stop(Exception):
        pass

    def handler(*_):
        raise Stop

    x = sympy_bela.Symbol("x")
    old = signal.signal(signal.SIGALRM, handler)
    start = time.monotonic()
    try:
        signal.setitimer(signal.ITIMER_REAL, 0.5)
        with pytest.raises(Stop):
            sympy_bela.hyperexpand(sympy_bela.hyper([1.0, 2], [3.0], x))
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, old)
    assert time.monotonic() - start < 30
