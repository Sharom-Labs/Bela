"""Ctrl-C stops `integrate` in the integration rules, in the check of their
answers, and in the methods after them."""


import pytest
from pristine_python import run_bela

CODE = """
import itertools, os, signal, threading, time
from sympy_bela.sympy import Symbol, integrate, symbols, sin, cos, sqrt, tan
a, b, c, d, e, m, n, x = symbols("a b c d e m n x")
f = INTEGRAND
signal.signal(signal.SIGINT, signal.default_int_handler)
integrate(1/(a + b*sin(x)), x)  # loads the rules
def interrupt():
    time.sleep(DELAY)
    os.kill(os.getpid(), signal.SIGINT)
threading.Thread(target=interrupt, daemon=True).start()
try:
    for i in itertools.count():
        integrate(f.subs(m, Symbol(f"m{i}")), x)
except KeyboardInterrupt:
    print("interrupted")
# The next integral is not affected.
assert integrate(cos(x), x) == sin(x)
print("fine")
"""


@pytest.mark.parametrize("delay", [0.02, 0.2])
@pytest.mark.parametrize(
    "integrand",
    [
        "(d + e*x**n)**2*(a + b*x**n + c*x**(2*n))**m",  # Appell functions
        "sqrt(a + b*sin(c + d*x))*(e + cos(c + d*x))**m/x",  # no rule applies
        "(a + b*tan(c + d*sqrt(x)))**m*x**n",
    ],
)
def test_interrupt_ends_integrate(integrand, delay):
    code = CODE.replace("DELAY", str(delay)).replace("INTEGRAND", integrand)
    # Without the interrupt it never ends. On its own time: the machine may pause it.
    result = run_bela(code, cpu=30)
    assert result.stdout.split() == ["interrupted", "fine"], result.stderr


RISCH = """
import signal
from sympy_bela.sympy import Symbol, exp, integrate, log

class Stop(Exception): pass

def stop(*_): raise Stop

signal.signal(signal.SIGALRM, stop)
for i in range(1, 13):
    x = Symbol(f"x{i}")
    inner = x + log(25 + x)
    outer = log(exp(x) + x*log(log(inner)))
    signal.setitimer(signal.ITIMER_REAL, 0.025*i)
    try:
        integrate((1 + log(log(inner))*outer)/(x*log(inner) + exp(x)*outer), x)
    except Stop:
        pass
    signal.setitimer(signal.ITIMER_REAL, 0)
print("fine")
"""


def test_interrupts_at_any_depth_of_the_risch_algorithm():
    # A step that failed because it was stopped was tried again to the end of
    # the stack. The moment for it is short: `scaling_ends_once_the_work_is_used_up`
    # (bela-polytools) tests that step itself, this the way out of all others.
    result = run_bela(RISCH, cpu=15)
    assert result.stdout.split() == ["fine"], result.stderr
