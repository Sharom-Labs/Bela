"""An interrupted isolation of roots leaves nothing unfinished behind."""

import signal

import pytest
from sympy_bela.sympy import CRootOf, symbols

x = symbols("x")


@pytest.mark.skipif(not hasattr(signal, "setitimer"), reason="needs an interval timer")
def test_an_index_means_the_same_root_after_an_interrupt():
    p = x**12 - x**5 + 2 * x + 3

    def values():
        return [complex(CRootOf(p, k, radicals=False).n(8)) for k in range(12)]

    def interrupt(*_):
        raise KeyboardInterrupt

    CRootOf.clear_cache()
    expected = values()
    previous = signal.signal(signal.SIGALRM, interrupt)
    try:
        for step in range(1, 13):
            CRootOf.clear_cache()
            try:
                signal.setitimer(signal.ITIMER_REAL, 0.002 * step)
                values()
                signal.setitimer(signal.ITIMER_REAL, 0)
            except KeyboardInterrupt:
                pass
            assert values() == expected
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, previous)
        CRootOf.clear_cache()
