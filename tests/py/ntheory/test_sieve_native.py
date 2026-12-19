"""SymPy's `Sieve` objects through the shared table: each script of method
calls runs on a fresh `Sieve` of SymPy and of bela, comparing every result,
exception and the documented prime list (`_list`) after each step."""

import copy
import importlib
import pickle

import pytest
import sympy as sp
import sympy_bela.sympy as sr


def gen(lib):
    return importlib.import_module(f"{lib.__name__}.ntheory.generate")


def state(s):
    return (list(s._list), list(s._tlist), list(s._mlist), s._n, s.sieve_interval)


def outcome(f):
    try:
        r = f()
        if hasattr(r, "__next__"):
            r = list(r)
        return ("ok", type(r).__name__, repr(r))
    except Exception as e:  # noqa: BLE001 - oracle comparison
        return (type(e).__name__, str(e))


def run(script, interval=1_000_000):
    out = []
    for lib in (sp, sr):
        log = []
        made = outcome(lambda lib=lib: gen(lib).Sieve(interval))
        if made[0] != "ok":
            log.append(made)
        else:
            s = gen(lib).Sieve(interval)
            for step in script:
                log.append(outcome(lambda step=step, s=s, lib=lib: step(s, lib)))
                log.append(list(s._list))
        out.append(log)
    assert out[0] == out[1]


SCRIPTS = {
    "docstrings": [
        lambda s, lib: 25 in s,
        lambda s, lib: s.extend(30),
        lambda s, lib: s[10],
        lambda s, lib: s.search(25),
        lambda s, lib: s.search(23),
        lambda s, lib: s.primerange(19),
        lambda s, lib: s.primerange(7, 19),
        lambda s, lib: s.totientrange(7, 18),
        lambda s, lib: s.mobiusrange(7, 18),
        lambda s, lib: repr(s),
    ],
    "extend_to_no": [
        lambda s, lib: s.extend_to_no(9),
        lambda s, lib: s.extend_to_no(100),
        lambda s, lib: s._reset(prime=True),
        lambda s, lib: s.extend_to_no(lib.Integer(20)),
        lambda s, lib: s.extend_to_no(2.0),
    ],
    "reset": [
        lambda s, lib: s.extend(100),
        lambda s, lib: s.totientrange(1, 50),
        lambda s, lib: s.mobiusrange(1, 60),
        lambda s, lib: s._reset(totient=True),
        lambda s, lib: s._reset(mobius=1),
        lambda s, lib: s._reset(),
        lambda s, lib: s._reset(prime=0, totient=0),
    ],
    "abandoned generators": [
        lambda s, lib: next(s.totientrange(1, 40)),
        lambda s, lib: s.totientrange(3, 20),
        lambda s, lib: next(s.mobiusrange(2, 30)),
        lambda s, lib: next(s.mobiusrange(2, 30)),
        lambda s, lib: s.mobiusrange(1, 40),
    ],
    "arguments": [
        lambda s, lib: s.primerange(lib.Rational(7, 2), 30.5),
        lambda s, lib: s.primerange(-5),
        lambda s, lib: s.primerange(10, 1),
        lambda s, lib: s.primerange(lib.Symbol("x")),
        lambda s, lib: s.totientrange(0, 1),
        lambda s, lib: s.totientrange(1, 2),
        lambda s, lib: s.mobiusrange(lib.Rational(1, 2), lib.Integer(5)),
        lambda s, lib: s.search(1),
        lambda s, lib: s.search(lib.Rational(9, 2)),
        lambda s, lib: s.search(97),
        lambda s, lib: s.search(98),
        lambda s, lib: s.extend(lib.Float(50.7)),
        lambda s, lib: s.extend("70"),
    ],
    "protocols": [
        lambda s, lib: [x in s for x in (-3, 0, 1, 2, 4, 9, 31, 2.0, "7")],
        lambda s, lib: 2**1000 in s,
        lambda s, lib: s[0],
        lambda s, lib: s[1],
        lambda s, lib: s[lib.Integer(30)],
        lambda s, lib: s[1:5],
        lambda s, lib: s[2:20:3],
        lambda s, lib: s[:5],
        lambda s, lib: s[1:],
        lambda s, lib: s[2.5],
        lambda s, lib: s["a"],
        lambda s, lib: [p for _, p in zip(range(12), s)],
    ],
    "block sieve": [
        lambda s, lib: s._primerange(18, 31),
        lambda s, lib: s._primerange(14, 170),
        lambda s, lib: s.extend(1000),
        lambda s, lib: s._primerange(1000, 1100),
    ],
}


@pytest.mark.parametrize("name", list(SCRIPTS))
@pytest.mark.parametrize("interval", [1, 10, 11, 1_000_000])
def test_script_matches_sympy(name, interval):
    run(SCRIPTS[name], interval)


@pytest.mark.parametrize("interval", [0, -1, 2.5, "a"])
def test_constructor_matches_sympy(interval):
    run([lambda s, lib: repr(s)], interval)


def test_pickle_and_copy_keep_the_tables():
    s = sr.Sieve(7)
    s.extend(200)
    list(s.totientrange(1, 30))
    for b in (pickle.loads(pickle.dumps(s)), copy.copy(s), copy.deepcopy(s)):
        assert type(b) is sr.Sieve
        assert state(b) == state(s)
        b.extend(400)
        assert len(b._list) > len(s._list)


def test_global_sieve_is_shared_with_primerange():
    # `primerange` takes the held primes first; past them SymPy compares
    # `-oo` with the primes it holds (the result depends on the growth).
    for lib in (sp, sr):
        gen(lib).sieve._reset()
    for lib in (sp, sr):
        gen(lib).sieve.extend(50)
    assert outcome(lambda: list(sp.primerange(-sp.oo, 20))) == outcome(
        lambda: list(sr.primerange(-sr.oo, 20))
    )
    assert outcome(lambda: list(sp.primerange(-sp.oo, 80))) == outcome(
        lambda: list(sr.primerange(-sr.oo, 80))
    )
    for lib in (sp, sr):
        gen(lib).sieve._reset()
    assert state(sp.sieve) == state(sr.sieve)
