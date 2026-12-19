"""Purity is an explicit memoization promise, never a GIL exemption."""

import threading

import pytest
import sympy_bela.sympy as s
from sympy_bela._engine_tools import pure
from sympy_bela._engine_tools import _pure_cache_hits
from sympy_bela._engine import set_num_threads
from sympy_bela.sympy.core.cache import clear_cache


def test_extension_only_and_identity():
    assert not hasattr(s, "pure")

    def measure(expr):
        return s.count_ops(expr)

    assert pure(measure) is measure
    assert measure.__bela_pure__ is True


def test_readonly_callables_and_bound_methods():
    from dataclasses import dataclass

    wrapped = pure(abs)
    assert wrapped(-3) == 3
    assert wrapped.__bela_pure__ is True

    @dataclass(frozen=True)
    class Measure:
        scale: int

        def __call__(self, value):
            return self.scale * value

        def measure(self, value):
            return self.scale + value

    obj = Measure(2)
    assert pure(obj)(3) == 6
    assert pure(obj.measure)(3) == 5
    assert not hasattr(Measure.measure, "__bela_pure__")
    with pytest.raises(TypeError, match="requires a callable"):
        pure(3)


def function_class(marked):
    class F(s.Function):
        calls = 0

        @classmethod
        def eval(cls, arg):
            cls.calls += 1  # Diagnostic instrumentation, not a meaningful effect.
            return 2 * arg

    return pure(F) if marked else F


def test_function_evaluation_equal_and_memoized():
    x = s.Symbol("pure_eval_x")
    unmarked = function_class(False)
    marked = function_class(True)
    plain = [s.srepr(unmarked(x)) for _ in range(4)]
    _pure_cache_hits(reset=True)
    cached = [s.srepr(marked(x)) for _ in range(4)]
    assert cached == plain
    assert marked.calls == 1
    assert unmarked.calls == 4
    assert _pure_cache_hits() > 0
    clear_cache()
    marked(x)
    assert marked.calls == 2


def test_individually_pure_eval():
    class F(s.Function):
        calls = 0

        @classmethod
        @pure
        def eval(cls, arg):
            cls.calls += 1
            return arg + 1

    x = s.Symbol("pure_individual_x")
    assert F(x) == F(x)
    assert F.calls == 1


def test_unmarked_subclass_does_not_inherit_promise():
    @pure
    class Parent(s.Function):
        pass

    class Child(Parent):
        calls = 0

        @classmethod
        def eval(cls, arg):
            cls.calls += 1
            return s.Integer(cls.calls)

    x = s.Symbol("pure_child_x")
    assert Child(x) != Child(x)
    assert Child.calls == 2


def test_debug_detects_false_function_promise(monkeypatch):
    @pure
    class Stateful(s.Function):
        calls = 0

        @classmethod
        def eval(cls, arg):
            cls.calls += 1
            return s.Integer(cls.calls)

    monkeypatch.setenv("BELA_PURE_DEBUG", "1")
    x = s.Symbol("false_pure_x")
    assert Stateful(x) == 1
    with pytest.raises(ValueError, match="declared pure.*different results"):
        Stateful(x)
    # The error must not leak to subsequent independent calls.
    assert s.sin(0) == 0


def test_pure_opaque_hooks_remain_on_caller_thread():
    caller = threading.get_ident()
    threads = []

    @pure
    class Label(s.Expr):
        def _eval_derivative(self, symbol):
            threads.append(threading.get_ident())
            return s.Integer(1)

    x = s.Symbol("pure_opaque_thread_x")
    with set_num_threads(3):
        expr = s.Matrix([Label(x + i) for i in range(24)])
        result = expr.jacobian([x])
        assert result == s.ones(24, 1)
    assert threads
    assert set(threads) == {caller}


def test_pure_hooks_remain_on_caller_thread():
    caller = threading.get_ident()
    threads = []

    @pure
    class F(s.Function):
        @classmethod
        def eval(cls, arg):
            threads.append(threading.get_ident())

        def _eval_is_real(self):
            threads.append(threading.get_ident())
            return True

    x = s.Symbol("pure_thread_x")
    with set_num_threads(3):
        expr = s.Matrix([F(x + i) for i in range(24)])
        result = expr.jacobian([x])
        assert result.shape == (24, 1)
    assert threads
    assert set(threads) == {caller}
