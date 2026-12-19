"""The constructor protocol (docs/design/general-capabilities.md, A7.6), side
by side with live SymPy: `object.__new__`'s argument check, the inherited
`dict.__init__` of a `dict` subclass (`sympy.stats.frv.FiniteDensity`)."""

import copy
import pickle

import pytest
import sympy
import sympy.stats.frv as ref_frv
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.stats.frv as our_frv
from sympy.physics.secondquant import BosonicBasis as RefBosonicBasis
from sympy_bela.sympy.physics.secondquant import BosonicBasis as OurBosonicBasis

PAIRS = {"sympy": (ref_frv, sympy), "sympy_bela": (our_frv, sympy_bela)}


def run(script):
    out = {}
    for name, mods in PAIRS.items():
        try:
            out[name] = ("ok", script(*mods))
        except Exception as e:  # noqa: BLE001 - the exception is the observation
            out[name] = (type(e).__name__, str(e))
    assert out["sympy_bela"] == out["sympy"]
    return out["sympy"]


def observe(f):
    """The result of `f()`, or its exception's class name and text."""
    try:
        return ("ok", f())
    except Exception as e:  # noqa: BLE001 - the exception is the observation
        return (type(e).__name__, str(e))


@pytest.mark.parametrize(
    ("args", "kwargs"),
    [
        (({7: 42},), {}),
        (([(1, 2), [3, 4], (1, 5)],), {}),
        (({1: 2},), {"a": 3}),
        ((), {"a": 1}),
        (({}, 1), {}),
        (([(1, 2, 3)],), {}),
        (([1],), {}),
        ((5,), {}),
        (("ab",), {}),
        ((["ab"],), {}),
    ],
)
def test_finite_density_construction(args, kwargs):
    def script(frv, top):
        d = frv.FiniteDensity(*args, **kwargs)
        return [type(d).__name__, dict(d), d.dict, type(d.dict) is dict, vars(d)]

    run(script)


def test_finite_density_call_and_live_sympify():
    def script(frv, top):
        x = top.Symbol("x")
        d = frv.FiniteDensity({x: top.Rational(1, 2), 1: top.Rational(1, 4)})
        r = [d(x), d("x"), d(1), d("1"), d(2), type(d(2)).__name__]
        return [str(v) for v in r]

    run(script)


def test_finite_density_python_semantics():
    def script(frv, top):
        d = frv.FiniteDensity({1: 2})
        d.note = [3]

        class Sub(frv.FiniteDensity):
            def __contains__(self, k):
                return super().__contains__(k)

        s = Sub({top.Integer(1): 5})
        r = [s(1), dict(copy.copy(d)), copy.copy(d).note is d.note]
        deep = copy.deepcopy(d)
        r += [dict(deep), deep.note == d.note, deep.note is not d.note]
        for protocol in range(6):
            p = pickle.loads(pickle.dumps(d, protocol))
            r.append((type(p).__name__, dict(p), p.note))
        return r

    run(script)


@pytest.mark.parametrize(
    ("args", "kwargs"), [((1,), {}), ((), {"probe": 1}), ((None,), {"probe": None})]
)
def test_default_constructor_rejects_arguments_like_source(args, kwargs):
    expected = observe(lambda: RefBosonicBasis(*args, **kwargs))
    assert expected == ("TypeError", "BosonicBasis() takes no arguments")
    assert observe(lambda: OurBosonicBasis(*args, **kwargs)) == expected
