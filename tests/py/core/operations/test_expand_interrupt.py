"""The user can stop a long expansion."""

import signal
import threading
import time

import pytest

from sympy_bela.sympy import cos, expand, exp, sin, symbols


class Stopped(Exception):
    pass


@pytest.mark.skipif(not hasattr(signal, "setitimer"), reason="needs a timer signal")
def test_a_signal_ends_the_product_of_long_sums():
    if threading.current_thread() is not threading.main_thread():
        pytest.skip("signals arrive in the main thread")
    xs = symbols("x:400")
    product = sum(map(sin, xs)) * sum(map(cos, xs)) * sum(map(exp, xs))

    def stop(*_):
        raise Stopped

    previous = signal.signal(signal.SIGALRM, stop)
    signal.setitimer(signal.ITIMER_REAL, 0.05)
    start = time.process_time()
    try:
        with pytest.raises(Stopped):
            expand(product)
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, previous)
    assert time.process_time() - start < 1.5
    small = sum(map(sin, xs[:30])) * sum(map(cos, xs[:30]))
    assert len(expand(small).args) == 900
