"""Serialization preserves native identity, exact structure and subclass state."""

import copy
import pickle
import subprocess
import sys

import pytest
import sympy
import sympy_bela.sympy as s
from bela_pickle import load_bela
from sympy_bela.sympy.combinatorics.free_groups import FreeGroup
from sympy_bela.sympy.core.singleton import Singleton
from sympy_bela.sympy.polys.domains.pythonrational import PythonRational


class StatefulSymbol(s.Symbol):
    def __new__(cls, name, *, tag=None):
        obj = s.Symbol.__xnew__(cls, name)
        obj.tag = tag
        return obj

    def __getnewargs_ex__(self):
        return (self.name,), {"tag": self.tag}

    def __getstate__(self):
        return {"tag": self.tag}


class PickleSingleton(s.Expr, metaclass=Singleton):
    pass


def _singletons():
    return [
        s.S.NegativeOne,
        s.S.Zero,
        s.S.One,
        s.S.Half,
        s.pi,
        s.E,
        s.I,
        s.oo,
        -s.oo,
        s.zoo,
        s.nan,
        s.S.GoldenRatio,
        s.S.TribonacciConstant,
        s.S.EulerGamma,
        s.S.Catalan,
        s.S.EmptySet,
        s.S.IdentityFunction,
        s.true,
        s.false,
        PickleSingleton(),
    ]


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_singleton_pickle_protocols(protocol):
    for obj in _singletons():
        if protocol < 2:
            with pytest.raises(NotImplementedError, match="protocol 2 or higher"):
                pickle.dumps(obj, protocol)
        else:
            assert pickle.loads(pickle.dumps(obj, protocol)) is obj


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_bound_reducer_roundtrips(protocol):
    for m in (sympy, s):
        method = m.pi.__reduce_ex__
        if protocol < 2:
            with pytest.raises(NotImplementedError):
                pickle.dumps(method, protocol)
        else:
            restored = pickle.loads(pickle.dumps(method, protocol))
            assert restored.__self__ is m.pi
            assert restored.__name__ == "__reduce_ex__"
            assert isinstance(restored(protocol=protocol), tuple)


def test_reducer_protocol_argument_matches_sympy():
    for m in (sympy, s):
        method = m.pi.__reduce_ex__
        for args, kwargs in [
            ((), {}),
            ((None,), {}),
            ((2,), {"protocol": 2}),
            ((), {"other": 2}),
        ]:
            with pytest.raises(TypeError):
                method(*args, **kwargs)
        assert isinstance(method(protocol=2), tuple)


@pytest.mark.parametrize("copier", [copy.copy, copy.deepcopy])
def test_singleton_copies(copier):
    for obj in _singletons():
        assert copier(obj) is obj


@pytest.mark.parametrize("protocol", range(2, pickle.HIGHEST_PROTOCOL + 1))
def test_exact_expression_roundtrips(protocol):
    x, y = s.symbols("pickle_x pickle_y")
    d = s.Dummy("d", positive=True)
    w = s.Wild("w", exclude=[x], properties=[int])
    f = s.Function("pickle_f", real=True, nargs=(1, 2))
    objects = [
        s.Symbol("a", positive=True, custom_flag=False),
        d,
        w,
        f,
        f(x),
        s.Add(y, x, evaluate=False),
        s.Mul(1, x, evaluate=False),
        s.CRootOf(x**3 + x + 3, 0),
        s.RootSum(x**3 + x + 3, s.exp),
        FreeGroup((x, y)),
        StatefulSymbol("tagged", tag=(d, x + y)),
    ]
    for obj in objects:
        data = pickle.dumps(obj, protocol)
        restored = load_bela(data)
        assert type(restored) is type(obj)
        assert restored == obj
        if isinstance(obj, s.Basic):
            assert restored.args == obj.args
        if isinstance(obj, StatefulSymbol):
            assert restored.tag == obj.tag
        if isinstance(obj, s.Dummy):
            assert restored.dummy_index == obj.dummy_index
        if isinstance(obj, s.Symbol):
            assert restored._assumptions_orig == obj._assumptions_orig


def test_constructor_metadata_and_singletons_in_fresh_processes(tmp_path):
    # One producer and two consumers: neither consumer has warmed helper globals.
    producer = r"""
import importlib, pickle, sys
import sympy_bela
import sympy_bela.sympy as s
sympy_bela.__path__.append(sys.argv[1])
m = importlib.import_module('sympy_bela.serialization_probe')
objects = [s.Integer(-1), s.Integer(0), s.Integer(1), s.Rational(1, 2),
    s.pi, s.E, s.I, s.oo, -s.oo, s.zoo, s.nan, s.S.GoldenRatio,
    s.S.TribonacciConstant, s.S.EulerGamma, s.S.Catalan,
    s.S.EmptySet, s.S.IdentityFunction]
for protocol in range(2, pickle.HIGHEST_PROTOCOL + 1):
    with open(sys.argv[1] + '/payload' + str(protocol), 'wb') as f:
        pickle.dump([objects, m.Holder.Value(37), m.Holder_dValue(41)], f, protocol)
"""
    consumer = r"""
import copy, importlib, pickle, sys
import sympy_bela
import sympy_bela.sympy as s
sympy_bela.__path__.append(sys.argv[1])
assert 'sympy_bela.serialization_probe' not in sys.modules
for protocol in range(2, pickle.HIGHEST_PROTOCOL + 1):
    with open(sys.argv[1] + '/payload' + str(protocol), 'rb') as f:
        objects, nested, escaped = pickle.load(f)
    m = importlib.import_module('sympy_bela.serialization_probe')
    for obj in objects:
        assert copy.copy(obj) is obj and copy.deepcopy(obj) is obj
    assert type(nested) is m.Holder.Value and nested.value == 37
    assert type(escaped) is m.Holder_dValue and escaped.value == 41
    assert nested.initialized == escaped.initialized == 1
    assert nested.__reduce_ex__(protocol)[0] is not escaped.__reduce_ex__(protocol)[0]
"""
    (tmp_path / "serialization_probe.py").write_text("""
class Holder:
    class Value:
        def __new__(cls, value):
            obj = object.__new__(cls)
            obj.value = value
            return obj
        def __init__(self, value):
            self.initialized = getattr(self, 'initialized', 0) + 1
        def __getnewargs__(self):
            return (self.value,)
class Holder_dValue(Holder.Value):
    pass
""")
    for code in [producer, consumer, consumer]:
        subprocess.run(
            [sys.executable, "-c", code, str(tmp_path)],
            check=True,
            capture_output=True,
            text=True,
            timeout=30,
        )


def test_deepcopy_memo_and_subclass_constructor_state():
    class Stateful(s.Expr):
        def __new__(cls, child):
            obj = s.Expr.__new__(cls)
            obj.child = child
            return obj

        def __getnewargs__(self):
            return ([],)

        def __getstate__(self):
            return {"child": self.child}

        def __setstate__(self, state):
            self.child = state["child"]

        def __init__(self, child):
            init_calls.append(child)

    init_calls = []
    child = []
    obj = Stateful(child)
    child.append(obj)
    init_calls.clear()
    memo = {}
    restored = copy.deepcopy([obj, obj], memo)
    assert restored[0] is restored[1] is memo[id(obj)]
    assert restored[0].child[0] is restored[0]
    assert not init_calls


def test_root_comparability_stays_exact_across_roundtrips():
    answers = []
    for m in (sympy, s):
        x, t = m.symbols("root_x root_t")
        poly = x**3 + x + 3
        objects = [m.CRootOf(poly, i) for i in range(3)]
        objects += [
            m.RootSum(poly, m.exp),
            m.RootSum(poly, m.Lambda(t, m.exp(m.I * t))),
        ]
        root_sum = objects[3]
        objects += [root_sum + 1, m.pi * root_sum, root_sum**2, m.sin(root_sum)]
        answers.append(
            [
                (
                    obj.is_number,
                    obj.is_comparable,
                    copy.deepcopy(obj).is_comparable,
                    pickle.loads(pickle.dumps(obj)).is_comparable,
                )
                for obj in objects
            ]
        )
    assert answers[0] == answers[1]


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_ground_rationals_all_protocols(protocol):
    for obj in [PythonRational(1, 7), PythonRational(-(2**180 + 1), 2**97)]:
        assert obj.numerator is obj.numerator
        assert obj.denominator is obj.denominator
        restored = pickle.loads(pickle.dumps(obj, protocol))
        assert type(restored) is type(obj)
        assert restored.numerator is restored.numerator
        assert restored.denominator is restored.denominator
        assert (restored.numerator, restored.denominator) == (
            obj.numerator,
            obj.denominator,
        )
