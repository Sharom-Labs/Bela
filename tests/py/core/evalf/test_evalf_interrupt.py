"""The user can stop every long evaluation."""

import signal
import threading
import time

import mpmath
import pytest

from sympy_bela.sympy import (
    Catalan, EulerGamma, I, N, Rational, Sum, Symbol, elliptic_f, elliptic_pi, erf, gamma, hyper, log, oo, pi, polylog, sin, sqrt,
    zeta,
)

k = Symbol("k")
third = Rational(1, 3)

LONG = {
    "gamma": lambda: N(gamma(third), 60000),
    "gamma of a complex number": lambda: N(gamma(third + I), 20000),
    "zeta": lambda: N(zeta(3), 200000),
    "pi": lambda: N(pi, 3000000),
    "Catalan": lambda: N(Catalan, 1000000),
    "EulerGamma": lambda: N(EulerGamma, 300000),
    "log": lambda: N(log(3 + sqrt(2)), 300000),
    "erf": lambda: N(erf(Rational(300) + I), 200000),
    "polylog": lambda: N(polylog(third, Rational(89, 100)), 5000),
    "hyper": lambda: N(hyper([third, Rational(1, 5)], [Rational(7, 3)], Rational(999, 1000)), 3000),
    "elliptic_f": lambda: N(elliptic_f(1 + I, Rational(9, 10)), 100000),
    "elliptic_pi": lambda: N(elliptic_pi(third, 1 + I, Rational(9, 10)), 60000),
    "sum": lambda: N(Sum(1 / (k**2 + sin(k)), (k, 1, oo)), 30),
    "nested": lambda: N(sum(sqrt(j + sqrt(j + 1)) for j in range(2, 1000)), 20000),
}


class Stopped(Exception):
    pass


@pytest.mark.skipif(not hasattr(signal, "setitimer"), reason="needs a timer signal")
@pytest.mark.parametrize("name", LONG)
def test_a_signal_ends_a_long_evaluation(name):
    if threading.current_thread() is not threading.main_thread():
        pytest.skip("signals arrive in the main thread")

    def stop(*_):
        raise Stopped

    previous = signal.signal(signal.SIGALRM, stop)
    signal.setitimer(signal.ITIMER_REAL, 0.05)
    start = time.process_time()
    try:
        LONG[name]()
    except Stopped:
        pass
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, previous)
    assert time.process_time() - start < 1.5


def test_values_after_an_interrupt_are_right():
    test_a_signal_ends_a_long_evaluation("gamma")
    test_a_signal_ends_a_long_evaluation("zeta")
    with mpmath.workdps(320):
        for ours, right in (
            (gamma(third), mpmath.gamma(mpmath.mpf(1) / 3)),
            (gamma(third + I), mpmath.gamma(mpmath.mpc(mpmath.mpf(1) / 3, 1))),
            (zeta(Rational(7, 2)), mpmath.zeta(mpmath.mpf(7) / 2)),
            (EulerGamma, mpmath.euler),
        ):
            value = mpmath.mpc(*(mpmath.mpf(str(part)) for part in ours.evalf(300).as_real_imag()))
            assert abs(value - right) < mpmath.mpf(10) ** -298
