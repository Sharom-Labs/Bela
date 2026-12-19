"""The public random module shares the generator used by internal callers."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.fixture(autouse=True)
def restore_random_state():
    modules = [
        importlib.import_module(M.__name__ + ".core.random") for M in (sympy, sympy_bela)
    ]
    states = [(m.rng.getstate(), m._assumptions_rng.getstate()) for m in modules]
    yield
    for m, (rng, assumptions) in zip(modules, states):
        m.rng.setstate(rng)
        m._assumptions_rng.setstate(assumptions)


@pytest.mark.parametrize("seed", [0, 13, "sympy_bela", b"sympy_bela"])
def test_seeded_stream_matches_sympy(seed):
    def run(M):
        r = importlib.import_module(M.__name__ + ".core.random")
        r.seed(seed)
        shuffled = list(range(8))
        r.shuffle(shuffled)
        assumptions = list(range(9))
        r._assumptions_shuffle(assumptions)
        return (
            r.random(),
            r.randint(-5, 9),
            r.randrange(2, 30, 3),
            r.choice("abcdef"),
            r.sample(range(20), 4),
            r.uniform(-2, 3),
            shuffled,
            assumptions,
            r.rng.getstate(),
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("name", ["_randrange", "_randint"])
def test_seeded_sequence_helpers_match_sympy(name):
    def run(M):
        r = importlib.import_module(M.__name__ + ".core.random")
        values = [0, 7, 1, 2, 4]
        f = getattr(r, name)(values)
        out = [f(1, 4), f(1, 4)]
        while True:
            try:
                out.append(f(1, 4))
            except ValueError as error:
                return out, values, str(error)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("rational", [False, True])
def test_random_complex_numbers_match_sympy(rational):
    def run(M):
        r = importlib.import_module(M.__name__ + ".core.random")
        r.seed(123)
        return str(r.random_complex_number(rational=rational))

    assert run(sympy_bela) == run(sympy)


def test_numeric_verification_helpers_match_sympy():
    def run(M):
        r = importlib.import_module(M.__name__ + ".core.random")
        r.seed(5)
        x = M.Symbol("x")
        return (
            r.verify_numerically(M.sin(x) ** 2 + M.cos(x) ** 2, 1, x),
            r.test_derivative_numerically(M.sin(x), x),
        )

    assert run(sympy_bela) == run(sympy) == (True, True)


rr = importlib.import_module("sympy_bela.sympy.core.random")


pr = importlib.import_module("sympy.core.random")


@pytest.mark.parametrize("seed", [0, 123, "hello", b"seed"])
@pytest.mark.parametrize("rational", [False, True])
def test_random_complex_number_seeds_and_continuation(seed, rational):
    rr.seed(seed)
    pr.seed(seed)
    for _ in range(3):
        actual = rr.random_complex_number(rational=rational)
        expected = pr.random_complex_number(rational=rational)
        assert str(actual) == str(expected)
    assert rr.rng.getstate() == pr.rng.getstate()


def test_random_complex_number_symbolic_bounds():
    rr.seed(0)
    pr.seed(0)
    actual = rr.random_complex_number(a=sympy_bela.Symbol("x"), c=3)
    expected = pr.random_complex_number(a=sympy.Symbol("x"), c=3)
    assert str(actual) == str(expected)
    assert rr.rng.getstate() == pr.rng.getstate()


@pytest.mark.parametrize("kwargs", [{"a": "bad"}, {"b": "bad"}])
def test_random_complex_number_invalid_span_draws(kwargs):
    rr.seed(0)
    pr.seed(0)
    with pytest.raises(TypeError):
        rr.random_complex_number(**kwargs)
    with pytest.raises(TypeError):
        pr.random_complex_number(**kwargs)
    assert rr.rng.getstate() == pr.rng.getstate()


def test_random_complex_number_degenerate_intervals():
    rr.seed(0)
    pr.seed(0)
    assert str(rr.random_complex_number(2, -1, 2, -1)) == str(
        pr.random_complex_number(2, -1, 2, -1)
    )
    assert rr.rng.getstate() == pr.rng.getstate()
