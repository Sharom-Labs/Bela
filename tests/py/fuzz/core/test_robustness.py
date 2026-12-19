"""Robustness: no input crashes, hangs or panics bela.

Each case runs in a worker subprocess (see ``robust_fuzz``) next to SymPy,
so a crash or a hang fails the test instead of the test run. The
regressions were found by fuzzing; the random cases are a small seeded
sample of the same fuzzer.
"""

import subprocess
import sys
import textwrap

import pytest
import support.comparison.robust_fuzz as rf

I, OO, NOO, ZOO, NAN = (("const", c) for c in ("I", "oo", "-oo", "zoo", "nan"))
X = ("sym", "x")
I_OO = ("pow", I, OO)

# (program, method): bela gives SymPy's result (or raises its exception).
REGRESSIONS = [
    # oo.extract_additively(1) recursed without end (stack overflow).
    *((("f", f, I_OO), "build") for f in ("sin", "cos", "tan", "sinh", "asin", "log")),
    # (I**oo)**(1/2) is not I**oo.
    (("f", "sqrt", I_OO), "build"),
    # AccumBounds + nan + 1 re-entered Add without end.
    (("add", ("add", ("f", "sec", OO), NAN), ("const", "GoldenRatio")), "build"),
    (("add", ("add", ("f", "cos", OO), ZOO), ("int", 1)), "build"),
    # Euler-Maclaurin summation of zeta(s, a) at an infinite s looped.
    (("f", "zeta", NOO, ("int", 3)), "evalf"),
    (("f", "euler", NOO), "evalf"),
    (("f", "Heaviside", ("f", "euler", NOO)), "build"),
    (("f", "zeta", NOO, ("rat", -1, 7)), "evalf"),
    # An invalid comparison while rebuilding panicked ("same context").
    (
        (
            "pw",
            ("f", "re", ("int", 2)),
            ("rel", "Gt", X, ("add", ("f", "gamma", ("int", 0)), ("f", "acoth", X))),
            ("f", "atan", ("f", "arg", ("int", 0))),
        ),
        "expand_complex",
    ),
    (
        (
            "pw",
            ("f", "Min", ("div", X, ("sym", "y")), ("f", "euler", ("int", 0))),
            (
                "rel",
                "Lt",
                ("f", "Mod", ("f", "tan", X), ("int", -10)),
                ("f", "root", ("rat", 1, 3), ("mul", I, ("float", "0.5"))),
            ),
            ("f", "rf", ("f", "exp", I), ("float", "3.0e-30")),
        ),
        "limit",
    ),
    # nsimplify of nan and zoo.
    (("add", NAN, ("int", 7)), "nsimplify"),
    (ZOO, "nsimplify"),
    (("pow", ("float", "0.5"), NAN), "nsimplify"),
    # Relational.evalf and Relational.expand(**hints).
    (("rel", "Lt", ("int", 100), ("neg", ("f", "fibonacci", ("sym", "y")))), "N"),
    (
        ("rel", "Le", ("mul", ("sym", "c"), ("int", -3)), ("float", "-0.5")),
        "expand_complex",
    ),
    # euler(nan) raises ValueError.
    (("f", "euler", NAN), "build"),
    # diff(rel, x) is an unevaluated Derivative.
    (("rel", "Lt", ("rat", 3, 7), ("f", "acot", ("mul", ("const", "pi"), X))), "diff"),
    # Booleans have no Expr methods (but a Symbol, also a Boolean, does).
    (("rel", "Lt", X, ("int", 1)), "as_real_imag"),
    (
        ("logic", "And", ("rel", "Lt", X, ("int", 1)), ("rel", "Gt", X, NOO)),
        "expand_complex",
    ),
    (("sym", "y"), "as_real_imag"),
    # A Float power past the range of a Float stays a power; Add and Mul
    # evaluated it again without end.
    (("mul", ("int", 0), ("pow", ("float", "0.5"), ("int", 2**64 + 1))), "build"),
    # frac(oo) is AccumBounds(0, 1).
    (("f", "frac", OO), "build"),
    (("f", "frac", ("f", "Max", ("f", "frac", NOO), ("int", 100))), "diff"),
]


@pytest.fixture(scope="module")
def driver():
    d = rf.Driver(sympy_cap=60.0, min_hang=60.0, ratio=20.0)
    yield d
    d.close()


@pytest.mark.parametrize("prog,method", REGRESSIONS)
def test_regression(driver, prog, method):
    r = driver.run(0, prog, method)
    assert r["kind"] == "ok", r


@pytest.mark.parametrize("seed", [20261020, 7])
def test_random(driver, seed):
    bad = []
    for i, (prog, method) in enumerate(rf.cases(seed, 40)):
        r = driver.run(i, prog, method)
        if r["kind"] in ("crash", "hang", "panic"):
            bad.append(r)
    assert not bad


def _run(code: str):
    return subprocess.run(
        [sys.executable, "-c", textwrap.dedent(code)],
        capture_output=True,
        text=True,
        timeout=300,
        check=False,
    )


DEEP = """
import threading
from sympy_bela.sympy import Function, Piecewise, Symbol, latex, pretty, sin, srepr

x, y = Symbol("x"), Symbol("y")
f = Function("f")
e = x
for _ in range(20000):
    e = f(e)
p = x
for i in range(3000):
    p = p ** (x + i)
w = x
for i in range(3000):
    w = Piecewise((w, x > i), (y, True))

def check(fn):
    try:
        fn()
    except RecursionError:
        return
    raise AssertionError("no RecursionError")

def run():
    for fn in (str, repr, srepr, latex, pretty):
        check(lambda: fn(e))
    check(lambda: e.subs(x, 1))
    check(lambda: e.diff(x))
    check(lambda: e.simplify())
    check(lambda: e.subs(x, 1.5).evalf())
    check(lambda: p.is_real)
    check(lambda: p.conjugate())
    check(lambda: w.as_real_imag())
    # Nothing poisoned: shallow work still works.
    assert str(f(f(x))) == "f(f(x))"
    assert sin(x).is_real is None

run()
t = threading.Thread(target=run)
t.start()
t.join()
print("done")
"""


def test_deep_recursion_raises():
    """Native recursion is bounded: RecursionError, as in SymPy, on the main
    thread and on a thread with a small stack, not a stack overflow."""
    r = _run("import threading\nthreading.stack_size(256 * 1024)\n" + DEEP)
    assert r.returncode == 0 and r.stdout.strip() == "done", r.stderr[-2000:]


def test_piecewise_numeric_lhs_terminates():
    # _canonical_coeff formerly divided by zero and Piecewise rebuilt itself.
    # Preserve termination while now matching SymPy's numeric ValueError.
    program = """
        from MODULE import Gt, Piecewise, Symbol, harmonic, oo, zoo
        x = Symbol("x")
        try:
            print(Piecewise((1, Gt(2, harmonic(zoo, -oo))), (x, True)))
        except Exception as error:
            print(type(error).__name__, str(error))
        """
    expected = _run(program.replace("MODULE", "sympy"))
    actual = _run(program.replace("MODULE", "sympy_bela.sympy"))
    assert expected.returncode == actual.returncode == 0, actual.stderr[-2000:]
    assert actual.stdout == expected.stdout
