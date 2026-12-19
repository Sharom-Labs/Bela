"""The canonical external rational path reuses the native QQ ground type."""

import importlib
import pickle
from fractions import Fraction

import pytest
import sympy_bela.sympy as sympy_bela


def test_canonical_ground_type_metadata():
    cls = importlib.import_module("sympy_bela.sympy.external.pythonmpq").PythonMPQ
    reference = importlib.import_module("sympy.external.pythonmpq").PythonMPQ
    assert cls.__module__ == reference.__module__
    assert cls.__name__ == reference.__name__
    assert cls.__qualname__ == reference.__qualname__
    assert repr(cls) == repr(reference)


def test_canonical_ground_type_identity():
    cls = importlib.import_module("sympy_bela.sympy.external.pythonmpq").PythonMPQ
    legacy = importlib.import_module("sympy_bela.sympy.polys.domains.pythonrational")
    assert cls is legacy.PythonMPQ is legacy.PythonRational is sympy_bela.QQ.dtype


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_canonical_ground_type_pickle_preserves_native_class(protocol):
    cls = importlib.import_module("sympy_bela.sympy.external.pythonmpq").PythonMPQ
    value = cls(2**257 + 1, 3**61)
    restored = pickle.loads(pickle.dumps(value, protocol=protocol))
    assert type(restored) is cls
    assert restored == value
    assert (restored.numerator, restored.denominator) == (
        value.numerator,
        value.denominator,
    )


@pytest.mark.parametrize("operation", ["add", "sub", "mul", "div", "pow"])
def test_canonical_arithmetic_has_exact_integer_certificates(operation):
    cls = importlib.import_module("sympy_bela.sympy.external.pythonmpq").PythonMPQ
    a, b = (2**127 + 1, 3**31), (5**37, 7**29)

    def compute(x, y):
        if operation == "add":
            return x + y
        if operation == "sub":
            return x - y
        if operation == "mul":
            return x * y
        if operation == "div":
            return x / y
        return x**-3

    got = compute(cls(*a), cls(*b))
    expected = compute(Fraction(*a), Fraction(*b))
    assert type(got) is cls
    assert (got.numerator, got.denominator) == (
        expected.numerator,
        expected.denominator,
    )


def test_native_pickle_never_imports_the_reference_package():
    import os
    import subprocess
    import sys

    script = """
import sys, importlib.abc, pickle
class NoReference(importlib.abc.MetaPathFinder):
    def find_spec(self, name, path=None, target=None):
        if name == 'sympy' or name.startswith('sympy.'):
            raise AssertionError('native rational imported the reference')
sys.meta_path.insert(0, NoReference())
from sympy_bela.sympy.external.pythonmpq import PythonMPQ
for protocol in range(pickle.HIGHEST_PROTOCOL + 1):
    q = PythonMPQ(2**257 + 1, 3**61)
    r = pickle.loads(pickle.dumps(q, protocol=protocol))
    assert type(r) is PythonMPQ and r == q
assert not any(name == 'sympy' or name.startswith('sympy.') for name in sys.modules)
"""
    subprocess.run(
        [sys.executable, "-c", script],
        env=dict(os.environ, PYTHONHASHSEED="0"),
        check=True,
        capture_output=True,
        text=True,
    )
