"""Permutation imports must not initialize unrelated groups and polyhedra."""

import subprocess
import sys


def test_permutation_import_is_lightweight_and_exports_keep_identity():
    code = """
import importlib
import sys
import sympy_bela.sympy.combinatorics as c
assert 'sympy_bela.combinatorics.polyhedron' not in sys.modules
from sympy_bela.sympy.combinatorics.permutations import Cycle, Permutation
assert c.Cycle is Cycle and c.Permutation is Permutation
assert 'sympy_bela.combinatorics.polyhedron' not in sys.modules
assert 'sympy_bela.combinatorics.pc_groups' not in sys.modules
assert Permutation([1, 2, 0]).size == 3
assert str(Cycle(1, 2)) == '(1 2)'
assert set(c.__all__) <= set(dir(c))
for name, family in c._EXPORTS.items():
    value = getattr(c, name)
    assert value is getattr(importlib.import_module('sympy_bela.combinatorics.' + family), name)
    assert c.__dict__[name] is value
assert c.polyhedron is importlib.import_module('sympy_bela.combinatorics.polyhedron')
namespace = {}
exec('from sympy_bela.sympy.combinatorics import *', namespace)
assert all(namespace[name] is getattr(c, name) for name in c.__all__)
try:
    c.not_an_export
except AttributeError:
    pass
else:
    raise AssertionError('missing exports must raise AttributeError')
"""
    subprocess.run(
        [sys.executable, "-c", code],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )
