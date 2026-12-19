"""The experimental worker pool (docs/design/parallelism.md): its controls,
and element-wise matrix ``simplify`` giving byte-identical results at 1 and
4 threads inside every settings context."""

import contextlib
import os
import subprocess
import sys
import threading
from concurrent.futures import ThreadPoolExecutor

import mpmath
import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela import _parallel
from sympy_bela._engine import get_num_threads, set_num_threads
from sympy_bela.sympy import (
    Function,
    Matrix,
    Rational,
    cos,
    exp,
    log,
    simplify,
    sin,
    sqrt,
    srepr,
    symbols,
)
from sympy_bela.sympy.core.parameters import distribute, evaluate
from sympy_bela.sympy.physics.quantum.gate import UGate
from sympy_bela.sympy.physics.quantum.represent import represent
from sympy_bela.sympy.tensor.tensor import TensorIndexType, _IndexStructure, tensor_indices

x, y, z = symbols("x y z")
r, a = symbols("r a", positive=True)


def test_default_is_one_thread():
    env = {k: v for k, v in os.environ.items() if k != "BELA_THREADS"}
    out = subprocess.run(
        [
            sys.executable,
            "-c",
            "from sympy_bela._engine import get_num_threads as g; print(g())",
        ],
        env=env,
        capture_output=True,
        text=True,
        check=True,
    )
    assert out.stdout.strip() == "1"


def test_environment_sets_the_size():
    env = dict(os.environ, BELA_THREADS="3")
    out = subprocess.run(
        [
            sys.executable,
            "-c",
            "from sympy_bela._engine import get_num_threads as g; print(g())",
        ],
        env=env,
        capture_output=True,
        text=True,
        check=True,
    )
    assert out.stdout.strip() == "3"


def test_set_and_context_manager():
    before = get_num_threads()
    try:
        set_num_threads(2)
        assert get_num_threads() == 2
        with set_num_threads(3):
            assert get_num_threads() == 3
        # The block changed this thread only, and is undone.
        assert get_num_threads() == 2
    finally:
        set_num_threads(before)
    assert get_num_threads() == before
    with pytest.raises(ValueError):
        set_num_threads(-1)
    with pytest.raises(ValueError):
        with set_num_threads(-1):
            pass
    assert get_num_threads() == before


def test_a_with_block_never_changes_the_process_wide_size():
    # Another thread sees the process-wide size at every moment of `with
    # set_num_threads(n)`, also between building and entering it (T0721).
    before = get_num_threads()
    seen = set()
    stop = threading.Event()

    def watch():
        while not stop.is_set():
            seen.add(get_num_threads())

    interval = sys.getswitchinterval()
    sys.setswitchinterval(1e-6)
    watcher = threading.Thread(target=watch)
    watcher.start()
    try:
        for _ in range(2000):
            with set_num_threads(before + 5):
                assert get_num_threads() == before + 5
            with set_num_threads(None):
                pass
    finally:
        stop.set()
        watcher.join()
        sys.setswitchinterval(interval)
    assert seen == {before}


def entries():
    """Entries with real simplify work (trigonometric, rational, radical,
    exponential and Float content)."""
    f = (r**2 - 2 * r + a**2) / (r**2 + a**2 * cos(x) ** 2)
    return [
        sin(x) ** 2 + cos(x) ** 2 + y / (y + 1),
        (x**2 - 1) / (x - 1) + f.diff(x) * f.diff(r),
        exp(x) * exp(y) / exp(x + y) + log(x * y) - log(x),
        sqrt(r**2 + 2 * r * a + a**2) - (r + a) + sin(2 * x) / cos(x),
        (f - 1) ** 2 / (f + 1),
        Rational(1, 3) * x + sympy_bela.Float("0.1", 30) * x**2 - x / 3,
        (sin(x) + cos(x)) ** 2 - 2 * sin(x) * cos(x),
        0,
        2 * x + 2 * y,
        f.diff(r, 2),
    ]


def run(threads, kwargs=None):
    m = Matrix(4, 3, entries() + [z, x * z])
    before = _parallel._par_regions_run()
    with set_num_threads(threads):
        out = srepr(simplify(m, **(kwargs or {})))
    return out, _parallel._par_regions_run() - before


@contextlib.contextmanager
def polys_config():
    from sympy_bela.sympy.polys.polyconfig import setup

    setup("USE_HEU_GCD", False)
    try:
        yield
    finally:
        setup("USE_HEU_GCD")


@contextlib.contextmanager
def no_context():
    yield


CONTEXTS = {
    "default": no_context,
    "evaluate_false": lambda: evaluate(False),
    "distribute_false": lambda: distribute(False),
    "mpmath_precision": lambda: mpmath.workdps(40),
    "polys_config": polys_config,
}


OPTIONS = [
    {"ratio": 1.0},
    {"rational": True},
    {"rational": None},
    {"inverse": True},
    {"doit": False},
]


def _fresh_matrix_results():
    """Results and region counts for every context case in a new interpreter.

    Whether a region runs depends on the calling thread's state: a thread
    whose tensor state is not at its default (any earlier use of
    `sympy.physics.hep` or tensor data, e.g. by test_native_parity.py in
    the same pytest worker) runs every region serially by design
    (docs/design/parallelism.md, tests/thread_locals.txt). Which files share
    a worker changes with the machine's load, so the counts are taken in a
    fresh process."""
    code = (
        "import json, sys\n"
        f"sys.path.insert(0, {os.path.dirname(__file__)!r})\n"
        "import test_parallel as t\n"
        "out = {}\n"
        "for name, ctx in t.CONTEXTS.items():\n"
        "    with ctx():\n"
        "        out[name] = (t.run(1), t.run(4))\n"
        "print(json.dumps(out))\n"
    )
    env = {k: v for k, v in os.environ.items() if k != "BELA_THREADS"}
    out = subprocess.run(
        [sys.executable, "-c", code],
        env=env,
        capture_output=True,
        text=True,
        check=True,
    )
    import json

    return json.loads(out.stdout.strip().splitlines()[-1])


@pytest.fixture(scope="module")
def fresh_matrix_results():
    return _fresh_matrix_results()


@pytest.mark.slow  # a fresh interpreter exercises the real large-matrix plans
@pytest.mark.parametrize("name", list(CONTEXTS))
def test_matrix_simplify_is_identical_at_1_and_4_threads(name, fresh_matrix_results):
    (serial, serial_regions), (parallel, regions) = fresh_matrix_results[name]
    assert parallel == serial
    assert serial_regions == 0
    if name != "evaluate_false":
        # The parallel path ran (rather than falling back to the serial loop).
        assert regions == 1


@pytest.mark.parametrize("i", range(len(OPTIONS)))
def test_options_are_identical(i):
    kwargs = OPTIONS[i]
    serial, _ = run(1, kwargs)
    parallel, _ = run(4, kwargs)
    assert parallel == serial


def test_custom_measure_is_identical():
    def measure(e):
        return len(str(e))

    serial, _ = run(1, {"measure": measure})
    parallel, _ = run(4, {"measure": measure})
    assert parallel == serial


def test_user_function_stays_on_the_calling_thread():
    calls = []

    class F(Function):
        @classmethod
        def eval(cls, arg):
            calls.append(arg)

    m = Matrix([[F(x) + sin(x) ** 2 + cos(x) ** 2, F(y) * 2 + 2]])
    serial = srepr(simplify(m))
    before = _parallel._par_regions_run()
    with set_num_threads(4):
        parallel = srepr(simplify(m))
    assert parallel == serial
    assert _parallel._par_regions_run() == before


def test_python_threads_running_regions_concurrently():
    import threading

    expected, _ = run(1)
    results = []

    def work():
        results.append(run(4)[0])

    threads = [threading.Thread(target=work) for _ in range(3)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert results == [expected] * 3


# -- phase 1: element-wise maps over matrices ---------------------------------
#
# Every call site runs at 1 and 4 threads under every settings context and
# must give the same srepr.


def big_entries():
    """Entries large enough for the cheap operations' size threshold
    (diff, expand, subs, xreplace, evalf): about 30k nodes in all."""
    out = []
    for k in range(1, 33):
        p = ((x + y + z + k) ** 5).expand()
        out.append(p * sin(x * k) + exp(y / k) * r)
        out.append(p / (x + k) + cos(z) * a**k)
    return out


def heavy_entries():
    return entries() + [z, x * z]


def phase1_cases():
    """``{name: fn}``: each ``fn()`` builds its matrix (inside the current
    settings context) and returns the operation's srepr."""
    from sympy_bela.sympy import cancel, expand, factor, trigsimp

    def heavy():
        return Matrix(4, 3, heavy_entries())

    def big():
        return Matrix(8, 8, big_entries())

    def in_place():
        m = heavy()
        r = m.simplify()
        return srepr(m if r is None else r)

    rule = {x: Rational(1, 3), y: r + a}
    cases = {
        "method_simplify": in_place,
        "immutable_simplify": lambda: srepr(heavy().as_immutable().simplify()),
        "simplify_ratio": lambda: srepr(heavy().as_immutable().simplify(ratio=1.0)),
        "applyfunc_simplify": lambda: srepr(heavy().applyfunc(simplify)),
        "applyfunc_factor": lambda: srepr(heavy().applyfunc(factor)),
        "applyfunc_cancel": lambda: srepr(heavy().applyfunc(cancel)),
        "applyfunc_trigsimp": lambda: srepr(heavy().applyfunc(trigsimp)),
        "applyfunc_expand": lambda: srepr(big().applyfunc(expand)),
        "trigsimp": lambda: srepr(trigsimp(heavy())),
        "expand": lambda: srepr(big().expand()),
        "diff": lambda: srepr(big().diff(x)),
        "diff_twice": lambda: srepr(big().diff(x, 2, y)),
        "jacobian": lambda: srepr(Matrix(big_entries()[:16]).jacobian([x, y, z, r])),
        "subs": lambda: srepr(big().subs(rule)),
        "subs_pairs": lambda: srepr(big().subs([(x, y), (y, 2)])),
        "xreplace": lambda: srepr(big().xreplace(rule)),
        "evalf": lambda: srepr(big().evalf()),
        "evalf_30": lambda: srepr(big().evalf(30)),
    }
    return cases


def phase1_run(name, threads):
    fn = phase1_cases()[name]
    before = _parallel._par_regions_run()
    with set_num_threads(threads):
        out = fn()
    return out, _parallel._par_regions_run() - before


PHASE1_CASES = list(phase1_cases())


@pytest.mark.parametrize("context", list(CONTEXTS))
@pytest.mark.parametrize("name", PHASE1_CASES)
def test_phase1_is_identical_at_1_and_4_threads(name, context):
    with CONTEXTS[context]():
        serial, serial_regions = phase1_run(name, 1)
        parallel, _ = phase1_run(name, 4)
    assert serial_regions == 0
    assert parallel == serial


def test_phase1_custom_measure_stays_serial():
    def measure(e):
        return len(str(e))

    m = Matrix(4, 3, heavy_entries())
    serial = srepr(m.as_immutable().simplify(measure=measure))
    before = _parallel._par_regions_run()
    with set_num_threads(4):
        parallel = srepr(m.as_immutable().simplify(measure=measure))
    assert parallel == serial
    assert _parallel._par_regions_run() == before


def in_new_thread(fn):
    """`fn()` on a new thread: this one may hold state that other tests set
    and that keeps its regions serial by design (a tensor's `.data`)."""
    with ThreadPoolExecutor(1) as pool:
        return pool.submit(fn).result()


def test_phase1_user_function_and_lambda_stay_serial():
    in_new_thread(check_user_function_and_lambda_stay_serial)


def check_user_function_and_lambda_stay_serial():
    class F(Function):
        @classmethod
        def eval(cls, arg):
            if arg.is_Integer:
                return arg + 1

    call = F(x)
    large = tuple(e + call for e in big_entries())

    def assert_serial(op, data):
        serial = srepr(op(Matrix(8, 8, data)))
        before = _parallel._par_regions_run()
        with set_num_threads(4):
            parallel = srepr(op(Matrix(8, 8, data)))
        assert parallel == serial
        assert _parallel._par_regions_run() == before

    for op in (
        lambda m: m.diff(x),
        lambda m: m.subs(x, 2),
        lambda m: m.applyfunc(lambda e: e.diff(y)),
        lambda m: m.evalf(),
    ):
        assert_serial(op, large)

    # Unlike the cheap operations, applyfunc(simplify) has no tree-size
    # floor. Check a native control so this fixture cannot pass just by
    # falling below a dispatch threshold.
    simple = tuple(k * y + (x**2 - 1) / (x - 1) for k in range(64))
    before = _parallel._par_regions_run()
    with set_num_threads(4):
        Matrix(8, 8, simple).applyfunc(simplify)
    assert _parallel._par_regions_run() > before
    assert_serial(lambda m: m.applyfunc(simplify), tuple(e + call for e in simple))


def _contract_tensor():
    lorentz = TensorIndexType("Lorentz", dummy_name="L")
    i, j, k = tensor_indices("i,j,k", lorentz)
    _IndexStructure.from_indices(i, j, -j, k).indices_canon_args()


def _represent_immutable_matrix():
    represent(UGate((0,), sympy_bela.ImmutableMatrix([[0, 1], [1, 0]])), nqubits=1)


@pytest.mark.parametrize("call", [_contract_tensor, _represent_immutable_matrix])
def test_regions_still_run_after(call):
    """A finished call leaves no thread state that keeps regions serial."""

    def regions_after():
        call()
        before = _parallel._par_regions_run()
        with set_num_threads(4):
            Matrix(2, 2, [k * y + (x**2 - 1) / (x - 1) for k in range(4)]).applyfunc(
                simplify
            )
        return _parallel._par_regions_run() - before

    assert in_new_thread(regions_after) == 1


def outcome(fn):
    try:
        return "ok", srepr(fn())
    except Exception as e:  # noqa: BLE001 - compare the exception type and message
        return type(e).__name__, str(e)


@pytest.mark.parametrize(
    "fn",
    [
        lambda m: m.evalf(-5),
        lambda m: m.evalf(0),
        lambda m: m.subs(x, 1 / (y - y)),
        lambda m: m.diff(x, -1),
        lambda m: m.xreplace({x: 0}).applyfunc(sympy_bela.cancel),
    ],
)
def test_phase1_failures_match_serial(fn):
    # Whatever the serial loop does (a value or an error), 4 threads do too.
    serial = outcome(lambda: fn(Matrix(8, 8, big_entries())))
    with set_num_threads(4):
        parallel = outcome(lambda: fn(Matrix(8, 8, big_entries())))
    assert parallel == serial


# -- phase 2: number theory and polys loops -----------------------------------
#
# ECM curve waves, the (prime, point) grid of the algebraic norm and of the
# multimodular resultant, and prime waves in the modular gcd and rref: each
# at 1 and 4 threads must give the same result (and the same error).


def phase2_cases():
    """``{name: fn}``: each ``fn()`` returns the operation's result as a
    string (or its error's type and message)."""
    from sympy_bela.sympy import QQ, Poly, factorint, resultant, sqf_part
    from sympy_bela.sympy.ntheory import ecm

    u = symbols("u")
    p1, q1 = 1000000007, 998244353
    p2, q2 = 10000000000037, 1000000000039
    p3, q3 = 1633333333400723, 1000000000000000000000007

    def norm():
        a = sqrt(2) + sqrt(3)
        k = QQ.algebraic_field(a)
        f = sum((i % 7 - 3 + (i % 3) * a) * x**i for i in range(81))
        return str(Poly(f, x, domain=k).norm())

    def norm_bivariate():
        k = QQ.algebraic_field(sqrt(2) + sqrt(3))
        a = sqrt(2) + sqrt(3)
        f = sum(
            (i - 2 * j + (i * j % 3) * a) * x**i * y**j
            for i in range(9)
            for j in range(9)
        )
        return str(Poly(f, x, y, domain=k).norm())

    def res():
        f = sum((i % 5 - 2 + (i % 4) * u + u**5 * (i % 2)) * x**i for i in range(21))
        g = sum((i % 3 - 1 + u**4 * (i % 5) - u) * x**i for i in range(19))
        return str(resultant(f, g, x))

    def res_skipped_points():
        # Leading coefficients vanishing at u = 1 and u = 3.
        f = (u - 1) * x**20 + sum((i % 5 - 2 + i * u**4) * x**i for i in range(20))
        g = (u - 3) * x**18 + sum((i % 3 + u**5 - i) * x**i for i in range(18))
        return str(resultant(f, g, x))

    def sqf():
        h = Poly(sum((7 * i % 23 - 11) * 10**20 * x**i for i in range(30)) + 1, x)
        cof = Poly(sum((3 * i % 13 - 6) * x**i for i in range(40)) + x**40, x)
        return str(sqf_part(h**2 * cof))

    def rref():
        m = Matrix(
            24,
            26,
            lambda i, j: Rational((i * 31 + j * 17) % 41 - 20, (i + 2 * j) % 5 + 1),
        )
        return str(m.rref())

    def rref_unlucky():
        # Two rows equal modulo the first prime (2147483647): a smaller rank there.
        m = Matrix(
            24,
            26,
            lambda i, j: Rational((i * 37 + j * 11) % 43 - 21, (i + j) % 4 + 1),
        )
        m[1, :] = m[0, :]
        m[1, 5] += 2147483647
        return str(m.rref())

    def guarded(fn):
        try:
            return fn()
        except ValueError as e:  # the error must match too
            return f"{type(e).__name__}: {e}"

    return {
        "ecm": lambda: str(ecm(p1 * q1, B1=2000, B2=20000, seed=7)),
        "ecm_large": lambda: str(ecm(p2 * q2, B1=10000, B2=100000, seed=3)),
        "ecm_bounds": lambda: guarded(
            lambda: ecm(p2 * q2, B1=200, B2=2000, max_curve=5, seed=1)
        ),
        "factorint_ecm": lambda: str(factorint(p3 * q3 * 6, use_ecm=True)),
        "norm": norm,
        "norm_bivariate": norm_bivariate,
        "resultant": res,
        "resultant_skipped_points": res_skipped_points,
        "sqf_part": sqf,
        "rref": rref,
        "rref_unlucky": rref_unlucky,
    }


def phase2_run(name, threads):
    from sympy_bela.sympy.ntheory.factor_ import factor_cache

    fn = phase2_cases()[name]
    # factorint would answer the second run from its cache.
    factor_cache.clear()
    before = _parallel._par_regions_run()
    with set_num_threads(threads):
        out = fn()
    return out, _parallel._par_regions_run() - before


PHASE2_CASES = list(phase2_cases())


@pytest.mark.parametrize("name", PHASE2_CASES)
def test_phase2_is_identical_at_1_and_4_threads(name):
    serial, serial_regions = phase2_run(name, 1)
    parallel, _ = phase2_run(name, 4)
    two, _ = phase2_run(name, 2)
    assert serial_regions == 0
    assert parallel == serial
    assert two == serial


def test_phase2_concurrent_python_threads():
    import threading

    names = ["ecm", "resultant", "rref"]
    expected = {n: phase2_run(n, 1)[0] for n in names}
    results = []

    def work(n):
        results.append((n, phase2_run(n, 4)[0]))

    threads = [threading.Thread(target=work, args=(n,)) for n in names * 2]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert sorted(results) == sorted((n, expected[n]) for n in names * 2)
