import json
import os
import subprocess
import sys
from threading import get_ident

import pytest
from sympy_bela import _parallel, set_num_threads, solve_many
from sympy_bela.sympy import Eq, Matrix, sin, solve, srepr, symbols

x, y = symbols("x y")
system = [x + y - 3, x - y - 1]


def test_shared_symbols_and_systems():
    equations = [system, x**2 - 1]
    expected = [solve(equation, [x, y]) for equation in equations]
    results = solve_many(equations, [x, y])
    assert results == expected
    assert type(results) is list
    assert list(map(type, results)) == list(map(type, expected))
    assert solve(system, [x, y]) == {x: 2, y: 1}


def test_per_entry_symbols_iterables_and_empty_input():
    entries = [(system, [x, y]), (Eq(x**2, 4), x), y - 1, (Matrix(system), [x, y])]
    expected = [
        solve(*entry) if isinstance(entry, tuple) else solve(entry) for entry in entries
    ]
    assert solve_many(entries) == expected
    assert solve_many(tuple(entries)) == expected
    assert solve_many(entry for entry in entries) == expected
    assert solve_many([]) == solve_many(()) == solve_many(entry for entry in ()) == []


@pytest.mark.parametrize(
    "outer", ["x - 1", type("Text", (str,), {})("x - 1"), "\ud800"]
)
def test_outer_string_is_not_a_collection(outer):
    with pytest.raises(TypeError, match="iterable of items, not a string"):
        solve_many(outer, x)


def test_general_iterables_and_repeated_systems():
    class Requests:
        def __iter__(self):
            return iter([system, [x**2 - 4], system])

    for items in (Requests(), {x - 1: None, x - 2: None}, {x - 2}, frozenset({x - 1})):
        assert solve_many(items, [x, y]) == [solve(f, [x, y]) for f in items]
    assert solve_many(items=iter([(x - 2, x), (x - 1, x), (x - 2, x)])) == [
        [2],
        [1],
        [2],
    ]
    with pytest.raises(TypeError):
        solve_many(x, x)


def test_strings_inside_the_collection_still_work():
    assert solve("x - 1", x) == [1]
    assert solve_many(["x - 1", "x**2 - 4"], x) == [
        solve("x - 1", x),
        solve("x**2 - 4", x),
    ]


def test_tuples_with_shared_arguments_are_an_error():
    with pytest.raises(TypeError, match="tuple entries.*shared"):
        solve_many([x - 1, (x - 2, x)], x)


@pytest.mark.parametrize(
    "flags", [{"dict": True}, {"set": True}, {"bela": {"conditions": True}}]
)
def test_options_and_result_types(flags):
    entries = [(system, [x, y]), (x**2 - 4, x), (x**2 + 1, x)]
    expected = [solve(*entry, **flags) for entry in entries]
    results = solve_many(entries, **flags)
    assert results == expected
    assert list(map(type, results)) == list(map(type, expected))


def test_generator_does_not_advance_past_first_error():
    advanced = []

    class Equation:
        def _sympy_(self):
            raise ValueError("first equation failed")

    def entries():
        yield Equation()
        advanced.append(True)
        raise RuntimeError("generator failed later")

    with set_num_threads(2), pytest.raises(ValueError, match="first equation failed"):
        solve_many(entries(), x)
    assert not advanced


def test_solve_error_stops_before_later_callback():
    seen = []
    error = ValueError("bad equation")

    class Equation:
        def __init__(self, n):
            self.n = n

        def _sympy_(self):
            seen.append(self.n)
            if self.n == 2:
                raise error
            return x - self.n

    with set_num_threads(2), pytest.raises(ValueError) as caught:
        solve_many([Equation(1), Equation(2), Equation(3)], x)
    assert caught.value is error
    assert seen == [1, 2]


def test_solve_workers_on_both_sides_of_a_caller_entry():
    caller = get_ident()

    class Equation:
        def _sympy_(self):
            assert get_ident() == caller
            assert _parallel._par_regions_run() == before + 1
            return x - 42

    left = [(x - 1) * (x + 2) * (x - 3) * (x + 4), 2 * sin(x) - 1]
    right = [(x - 2) * (x + 3) * (x - 4) * (x + 5), 3 * sin(x) - 1]
    expected = [solve(eq, x) for eq in [*left, x - 42, *right]]
    with set_num_threads(2):
        before = _parallel._par_regions_run()
        actual = solve_many([*left, Equation(), *right], x)
        assert _parallel._par_regions_run() == before + 2
    assert list(map(srepr, actual)) == list(map(srepr, expected))


def test_tiny_jobs_do_not_start_workers():
    with set_num_threads(4):
        before = _parallel._par_regions_run()
        assert solve_many([x - 1, x - 2], x) == [[1], [2]]
        assert _parallel._par_regions_run() == before


PROCESS_CASES = r"""
import json, random, re, sys
from sympy_bela import _parallel, solve_many
from sympy_bela.sympy import Dummy, Eq, Rational, solve, srepr, symbols

x, y = symbols('x y')
threads, mode = int(sys.argv[1]), sys.argv[2]
assert _parallel.get_num_threads() == threads
rng = random.Random(11)
marker = Dummy('marker').dummy_index
z = Dummy('z')
requests = [
    ((x - 1)*(x + 2)*(x - 3)*(x + 4), x),
    (x**2 + z*x + 1, x),
    (Eq(x**2, 4), x),
    ([(x + 1)**2 + y - 4, x - y], [x, y]),
    ([x + y - 1, x - y - 3], [x, y]),
    (x**2 + 1, x),
    (x**Rational(1, 2) + x**Rational(1, 3) - 2, x),
    ([1/x - 1/y, x+y-3], [x, y]),
    (x**6+3*x+1, x),
] + [(x**2 - i*x + i, x) for i in rng.sample(range(2, 26), 14)]
rng.shuffle(requests)
solve(x**2 - 1, x)
before = _parallel._par_regions_run()
results = [solve(*args) for args in requests] if mode == 'serial' else solve_many(requests)
regions = _parallel._par_regions_run() - before

def snapshot(e):
    structural = re.sub(r'dummy_index=(\d+)', lambda m: f'dummy_index={int(m[1])-marker}', srepr(e))
    return type(e).__name__, str(e), structural

print(json.dumps([list(map(snapshot, results)), regions]))
"""


@pytest.mark.parametrize("threads", [1, 2, 4])
def test_fresh_process_matches_scalar_solves(threads):
    def run(mode):
        result = subprocess.run(
            [sys.executable, "-c", PROCESS_CASES, str(threads), mode],
            env=dict(os.environ, PYTHONHASHSEED="0", BELA_THREADS=str(threads)),
            capture_output=True,
            text=True,
            timeout=45,
            check=False,
        )
        assert result.returncode == 0, result.stderr
        return json.loads(result.stdout)

    expected, _ = run("serial")
    actual, regions = run("batch")
    assert actual == expected
    if threads > 1:
        assert regions > 0
