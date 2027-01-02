"""devise_plan takes one shift after the other, which is long for parameters
far from those of a known formula. The native loop runs the host's signal
handlers once per shift."""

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
def test_long_devise_plan_is_interruptible():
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
            sympy_bela.hyperexpand(sympy_bela.hyper([1, 2], [2000], x))
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, old)
    assert time.monotonic() - start < 30


def test_a_plan_for_integral_decimals_ends():
    x = sympy_bela.Symbol("x")
    value = sympy_bela.hyperexpand(sympy_bela.hyper([1.0, 2], [3.0], x))
    # -6 - 18*log(2/3) at x = 1/3.
    assert (
        abs(float(value.subs(x, sympy_bela.Rational(1, 3))) - 1.2983719459469601)
        < 1e-12
    )
