import json
import os
import sys
import warnings
from threading import get_ident

import pytest
from pristine_python import run_limited
from sympy_bela import _parallel, integrate_many, set_num_threads
from sympy_bela.sympy import (
    Function,
    Integral,
    Matrix,
    Q,
    S,
    Symbol,
    assuming,
    cos,
    exp,
    integrate,
    oo,
    sin,
    srepr,
)

x = Symbol("x")
y = Symbol("y")


def test_integrate_many():
    assert integrate_many([]) == []
    assert integrate_many((f for f in ()), x) == []
    assert integrate("x", x) == x**2 / 2
    with pytest.raises(TypeError, match="cannot convert list"):
        integrate([x], x)
    assert integrate_many(["x", "x**2"], x) == [x**2 / 2, x**3 / 3]
    assert integrate_many([("x", x), "x**2"]) == [x**2 / 2, x**3 / 3]
    assert integrate_many((), x) == []
    assert integrate_many((x, x**2), x) == [x**2 / 2, x**3 / 3]
    assert integrate_many((f for f in [x, x**2]), x) == [x**2 / 2, x**3 / 3]
    matrix = Matrix([[x, x**2]])
    answers = integrate_many([x**2, (y, (y, 0, 1)), (x * y, x, y), (matrix, x)])
    expected = [
        integrate(x**2),
        integrate(y, (y, 0, 1)),
        integrate(x * y, x, y),
        integrate(matrix, x),
    ]
    assert answers == expected
    assert [type(a) for a in answers] == [type(a) for a in expected]
    assert integrate_many([(exp(-x), (x, 0, oo))], conds="separate", bela={}) == [
        integrate(exp(-x), (x, 0, oo), conds="separate", bela={})
    ]


class StringSubclass(str):
    pass


@pytest.mark.parametrize("outer", ["x", StringSubclass("x"), "\ud800"])
def test_outer_string_is_not_a_collection(outer):
    with pytest.raises(TypeError, match="iterable of items, not a string"):
        integrate_many(outer, x)


def test_general_iterables_and_repeated_entries():
    class Requests:
        def __iter__(self):
            return iter([x**2, x, x**2])

    for items in (Requests(), {x**2: None, x: None}, {x, x**2}, frozenset([x, x**2])):
        assert integrate_many(items, x) == [integrate(f, x) for f in items]
    assert integrate_many(items=iter([x**2, x, x**2])) == [
        x**3 / 3,
        x**2 / 2,
        x**3 / 3,
    ]
    assert integrate(x, x) == x**2 / 2
    with pytest.raises(TypeError):
        integrate_many(x, x)


def test_error_order_and_unevaluated_entry():
    f = Function("f")(x)
    with set_num_threads(4):
        assert integrate_many([x, f, x**2], x) == [x**2 / 2, Integral(f, x), x**3 / 3]
        with pytest.raises(ValueError, match="specify dummy variables"):
            integrate_many([sin(x**2), x + y, ()])
        with pytest.raises(TypeError, match="tuple entries.*shared"):
            integrate_many([x, (y, y)], x)
        with pytest.raises(ValueError, match="bela"):
            integrate_many([x], x, bela={"unknown": True})

    advanced = []

    def broken():
        yield x + y
        advanced.append(True)
        raise RuntimeError("generator failed")

    with pytest.raises(ValueError, match="specify dummy variables"):
        integrate_many(broken())
    assert not advanced
    with pytest.raises(RuntimeError, match="generator failed"):
        integrate_many(broken(), x)


def test_workers_replay_the_first_error_by_position():
    z = Symbol("z")
    f = (x + 1) ** 5 + x**7
    with set_num_threads(2):
        before = _parallel._par_regions_run()
        with pytest.raises(ValueError, match=r"specify dummy variables for x \+ y"):
            integrate_many([(f, x), x + y, x + z])
        assert _parallel._par_regions_run() > before


def test_callbacks_and_assumptions_stay_on_the_caller():
    caller = get_ident()

    class Hook:
        def _eval_Integral(self, *limits, **kwargs):
            assert get_ident() == caller
            return S(42)

    with set_num_threads(4):
        assert (
            integrate_many([exp(x**2 + 3 * x), Hook(), sin(x**2 + 3 * x)], x)[1] == 42
        )
        a = Symbol("a")
        requests = [(exp(-a * x), (x, 0, oo)), (exp(-a * x) * x**2, (x, 0, oo))]
        with assuming(Q.positive(a)):
            assert integrate_many(requests) == [
                integrate(*request) for request in requests
            ]


def test_callback_error_stops_before_the_next_entry():
    seen = []

    class CallbackError(Exception):
        pass

    error = CallbackError("integral callback failed")

    class Hook:
        def __init__(self, index):
            self.index = index

        def _eval_Integral(self, *limits, **kwargs):
            seen.append(self.index)
            if self.index == 2:
                raise error
            return S(42)

    with set_num_threads(4), pytest.raises(CallbackError) as caught:
        integrate_many([Hook(1), Hook(2), Hook(3)], x)
    assert caught.value is error
    assert seen == [1, 2]


def test_default_stays_at_one_thread():
    env = os.environ.copy()
    env.pop("BELA_THREADS", None)
    run_limited(
        [
            sys.executable,
            "-c",
            "from sympy_bela import _parallel; assert _parallel.get_num_threads() == 1",
        ],
        env=env,
        cpu=15,
    ).check_returncode()


def test_tiny_and_singleton_skip_the_pool():
    with set_num_threads(4):
        before = _parallel._par_regions_run()
        assert integrate_many([x], x) == [x**2 / 2]
        assert integrate_many([x**2, x**3], x) == [x**3 / 3, x**4 / 4]
        assert _parallel._par_regions_run() == before


PROCESS_CASES = r"""
import json, random, re, sys
from sympy_bela import _parallel, integrate_many
from sympy_bela.sympy import (Dummy, Rational, atan, cos, cosh, exp, integrate, log,
                            oo, sec, sin, sinh, sqrt, srepr, symbols, tan, tanh)

threads, seed, warm = map(int, sys.argv[1:4])
mode = sys.argv[4]
assert _parallel.get_num_threads() == threads
rng = random.Random(seed)
x, a = symbols('x a')
marker = Dummy('marker')
base = marker.dummy_index
y = Dummy('y')
ratio = (cosh(x) - sinh(x)) / (sinh(x) + cosh(x))
requests = [
    (ratio, x), (exp(-x*x), x), (sin(x*x), x), (cos(x*x), x),
    (sin(2*x*x)+1, x), (cos(x*x+2*x+3), x), (sin(x*x)**2, x),
    (tanh(x), x), (sec(x), x), (exp(x)*cos(x), x), (sin(x)/(x+1), x),
    (1/(x**5 + x + 1), x), (sqrt(x*x + 1), x), (log(x)**2, x),
    (atan(x), x), (tan(x)**3, (x, 0, Rational(1, 3))), (exp(a*x), x),
    (exp(-x*x), (x, -oo, oo)), (exp(-a*x), (x, 0, oo)),
    (exp(-x) * x**a, (x, 0, oo)), (log(x)/x, (x, 1, 2)),
    (y * x, x, (y, 0, 1)), (y * x, x), (x**x, x), (ratio, x),
]
requests += [(x**n + cos(n*x), x) for n in rng.sample(range(1, 24), 12)]
rng.shuffle(requests)
if warm:
    for f in [sin(x*x), exp(-x*x), 1/(x*x + 1), ratio]:
        integrate(f, x)
before = _parallel._par_regions_run()
if mode == 'serial':
    answers = [integrate(*r) for r in requests]
else:
    answers = integrate_many(requests)
regions = _parallel._par_regions_run() - before
for request, answer in zip(requests, answers):
    if request == (ratio, x):
        assert answer == -exp(-2*x)/2, answer

def snapshot(e):
    # The automatic indices start at a different process-wide offset. Test
    # their positions relative to the marker, not the random offset itself.
    representation = re.sub(r'dummy_index=(\d+)',
                            lambda m: f'dummy_index={int(m[1])-base}', srepr(e))
    return [type(e).__name__, str(e), representation]

print(json.dumps([list(map(snapshot, answers)), regions]))
"""


@pytest.mark.parametrize("seed,warm", [(4, 0), (17, 1)])
def test_batch_matches_scalar_in_fresh_processes(seed, warm):
    def run(threads, mode):
        process = run_limited(
            [
                sys.executable,
                "-c",
                PROCESS_CASES,
                str(threads),
                str(seed),
                str(warm),
                mode,
            ],
            env=dict(os.environ, PYTHONHASHSEED="0", BELA_THREADS=str(threads)),
            capture_output=True,
            text=True,
            cpu=90,
        )
        assert process.returncode == 0, process.stderr
        return json.loads(process.stdout)

    reference, _ = run(1, "serial")
    for n in [1, 2, 4]:
        answers, regions = run(n, "batch")
        assert answers == reference
        if n > 1:
            one_at_a_time, _ = run(n, "serial")
            assert answers == one_at_a_time
            assert regions > 0


def test_polynomial_primitives_on_workers():
    items = [(x + i) ** 5 + x**7 for i in range(1, 16)]
    with set_num_threads(2):
        before = _parallel._par_regions_run()
        actual = integrate_many(items, x)
        assert _parallel._par_regions_run() > before
    expected = [integrate(e, x) for e in items]
    assert actual == expected
    assert list(map(srepr, actual)) == list(map(srepr, expected))


def test_general_workers_on_both_sides_of_a_caller_entry():
    caller = get_ident()

    class Hook:
        def _eval_Integral(self, *limits, **kwargs):
            assert get_ident() == caller
            assert _parallel._par_regions_run() == before + 1
            warnings.warn("caller integral", UserWarning, stacklevel=2)
            return S(42)

    left = [(sin(x) / (x + 1), x), (cos(x**2), x)]
    right = [(1 / (2 + S.ImaginaryUnit * cos(x)), (x, 0, 2 * S.Pi)), (exp(-(x**2)), x)]
    expected = [
        *(integrate(*args) for args in left),
        S(42),
        *(integrate(*args) for args in right),
    ]
    with set_num_threads(2):
        before = _parallel._par_regions_run()
        with pytest.warns(UserWarning, match="caller integral") as seen:
            actual = integrate_many([*left, Hook(), *right])
        assert _parallel._par_regions_run() == before + 2
    assert len(seen) == 1
    assert list(map(srepr, actual)) == list(map(srepr, expected))


def test_ctrl_c_stops_batch_and_leaves_pool_usable():
    code = r"""
import os, signal, threading
from sympy_bela import _parallel, integrate_many, set_num_threads
from sympy_bela.sympy import Ci, Integral, Si, cos, integrate, sin, sqrt, srepr, symbols
signal.signal(signal.SIGINT, signal.default_int_handler)
set_num_threads(2)
x = symbols('x')
requests = [sin(x*x+n*x)/(x+n) for n in range(1, 65)]
before = _parallel._par_regions_run()
stop = threading.Event()

def interrupt():
    while not stop.wait(0.001):
        if _parallel._par_regions_run() > before:
            if stop.wait(0.020):
                return
            os.kill(os.getpid(), signal.SIGINT)
            return

sender = threading.Thread(target=interrupt, daemon=True)
sender.start()
try:
    integrate_many(requests, x)
except KeyboardInterrupt:
    pass
else:
    raise AssertionError('expected KeyboardInterrupt inside an integration region')
finally:
    stop.set()
    sender.join(5)
assert integrate_many([x**2, x**3], x) == [x**3/3, x**4/4]
requests = [sin(x)/(x+1), cos(x*x)]
before = _parallel._par_regions_run()
values = integrate_many(requests, x)
assert _parallel._par_regions_run() == before + 1
assert list(map(srepr, values)) == [srepr(integrate(f, x)) for f in requests]
assert values[0] == cos(1)*Si(x + 1) - sin(1)*Ci(x + 1)
assert not integrate(sqrt(3 + sin(x)), x).has(Integral)
"""
    process = run_limited(
        [sys.executable, "-c", code],
        capture_output=True,
        text=True,
        cpu=30,
    )
    assert process.returncode == 0, process.stderr


@pytest.mark.parametrize(
    ("single", "message"),
    [
        (Symbol("x"), "not a single expression; wrap it in a list"),
        ("x**2", "wrap a single request in a list"),
    ],
)
def test_a_single_request_says_what_is_missing(single, message):
    with pytest.raises(TypeError, match=message):
        integrate_many(single)
