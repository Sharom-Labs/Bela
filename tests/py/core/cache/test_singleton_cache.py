"""Singleton attribute installation and replacement in an isolated registry process."""

import subprocess
import sys

import pytest


@pytest.mark.parametrize("installed", [False, True])
def test_replaced_singleton_classes_are_collected(installed):
    code = f"""
import gc, weakref
import sympy_bela.sympy as s
from sympy_bela.sympy.core.singleton import Singleton

def make():
    class SingletonGCProbe(s.Expr, metaclass=Singleton):
        pass
    if {installed!r}:
        assert s.S.SingletonGCProbe is SingletonGCProbe()
    return weakref.ref(SingletonGCProbe)

refs = [make() for _ in range(32)]
gc.collect()
assert all(ref() is None for ref in refs[:-1]), 'retired singleton classes leaked'
assert refs[-1]() is not None, 'the current registry entry must remain alive'
"""
    subprocess.run(
        [sys.executable, "-c", code],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )


def test_class_instance_cycles_and_native_expression_owners():
    code = """
import gc, weakref
import sympy_bela.sympy as s

def cycle():
    class ClassCycleProbe(s.Expr):
        pass
    ClassCycleProbe.instance = ClassCycleProbe()
    ClassCycleProbe.instance.bound_reducer = ClassCycleProbe.instance.__reduce_ex__
    return weakref.ref(ClassCycleProbe)

refs = [cycle() for _ in range(16)]
gc.collect()
assert all(ref() is None for ref in refs)

def expression():
    class NativeOwnerProbe(s.Expr):
        pass
    obj = NativeOwnerProbe()
    return weakref.ref(NativeOwnerProbe), obj + s.Symbol('x')

ref, expr = expression()
from sympy_bela.sympy.core.cache import clear_cache
clear_cache()
gc.collect()
assert ref() is not None, 'a live native expression must retain its class'
assert any(type(term) is ref() for term in expr.args)
del expr
# Arithmetic/assumption caches may own nodes, just as SymPy caches do.
clear_cache()
gc.collect()
assert ref() is None, 'the last native owner was released'
"""
    subprocess.run(
        [sys.executable, "-c", code],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )


def test_root_comparability_does_not_keep_symbol_subclasses_alive():
    code = """
import gc, weakref
import sympy_bela.sympy as s
from sympy_bela.sympy.core.cache import clear_cache

def make():
    class RootSymbol(s.Symbol):
        pass
    x = RootSymbol('root_comparable_gc')
    root = s.RootSum(x**3 + x + 3, s.exp)
    assert root.is_number is False
    assert root.is_comparable is False
    return weakref.ref(RootSymbol), root

ref, root = make()
assert ref() is not None
clear_cache()
del root
gc.collect()
clear_cache()
gc.collect()
assert ref() is None, 'comparability checks retained a user symbol class'
"""
    subprocess.run(
        [sys.executable, "-c", code],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )
