"""Cold imports must stay small without losing registration or exports."""

import subprocess
import sys

import pytest


@pytest.mark.parametrize("first", ["permutations", "groups"])
def test_permutation_registration_in_both_import_orders(first):
    code = f"""
import pickle
import sys
if {first!r} == 'groups':
    from sympy_bela.sympy.combinatorics.perm_groups import PermutationGroup
from sympy_bela.sympy.combinatorics.permutations import Permutation, Cycle
p = Permutation([1, 2, 0])
assert p.args == ()
assert list(p ** 3) == [0, 1, 2]
assert Cycle(0, 1, 2).list(3) == [1, 2, 0]
assert pickle.loads(pickle.dumps(p)) == p
if {first!r} == 'permutations':
    assert 'sympy_bela.combinatorics.perm_groups' not in sys.modules
from sympy_bela.sympy.combinatorics.perm_groups import PermutationGroup
from sympy_bela.sympy.combinatorics import Permutation as public_perm
assert public_perm is Permutation
g = PermutationGroup(p)
assert g.order() == 3
assert g.stabilizer(0).order() == 1
assert pickle.loads(pickle.dumps(g)) == g
"""
    subprocess.run([sys.executable, "-c", code], check=True, timeout=30)


@pytest.mark.parametrize(
    "entry",
    [
        "sympy_bela.sympy.diffgeom",
        "sympy_bela.sympy.diffgeom.diffgeom",
        "sympy_bela.sympy.diffgeom.manifold",
    ],
    # Preserve the IDs already recorded in the append-only slow list.
    ids=lambda entry: entry.replace("sympy_bela.sympy.", "sympy_bela.", 1),
)
def test_manifold_import_defers_fields_but_coordinate_operations_load_them(entry):
    code = f"""
import importlib
import pickle
import sys
import sympy_bela.sympy as s
module = importlib.import_module({entry!r})
Manifold = module.Manifold
m = Manifold('lazy-import-M', 2)
assert str(m.name) == 'lazy-import-M'
assert m.dim == s.Integer(2)
assert all(isinstance(arg, s.Basic) for arg in m.args)
assert 'sympy_bela.diffgeom.fields' not in sys.modules
assert pickle.loads(pickle.dumps(m)) == m
cs = module.CoordSystem('lazy-import-C', module.Patch('lazy-import-P', m), s.symbols('x y', real=True))
x, y = cs.base_scalars()
assert 'sympy_bela.diffgeom.fields' in sys.modules
from sympy_bela.sympy.diffgeom import BaseScalarField, Differential, Manifold as public_manifold
from sympy_bela.sympy.diffgeom.diffgeom import BaseScalarField as direct_scalar
assert public_manifold is Manifold
assert direct_scalar is BaseScalarField
assert isinstance(x, BaseScalarField)
assert cs.base_vector(0)(x) == 1
assert cs.base_vector(0)(y) == 0
assert isinstance(cs.base_oneform(0), Differential)
assert pickle.loads(pickle.dumps(cs)) == cs
namespace = {{}}
exec('from sympy_bela.sympy.diffgeom import *', namespace)
assert namespace['Manifold'] is Manifold
assert namespace['BaseScalarField'] is BaseScalarField
assert 'Manifold' in dir(importlib.import_module('sympy_bela.sympy.diffgeom'))
"""
    subprocess.run([sys.executable, "-c", code], check=True, timeout=30)


@pytest.mark.slow
def test_cold_dialect_import_skips_backends_until_they_are_used():
    """An exact calculation needs neither a numerical context nor an XML DOM."""
    code = """
import sys
import sympy_bela.sympy as s

x = s.Symbol('x')
assert s.diff(x * x, x) == 2 * x
assert 'mpmath' not in sys.modules
assert 'xml.dom.minidom' not in sys.modules

assert s.hyperexpand(s.hyper([], [], x)) == s.exp(x)
assert str(s.RR('1.25')) == '1.25'
assert s.RR.to_sympy(s.RR('1.25')) == s.Float('1.25')
from sympy_bela.sympy.polys import NoConvergence
from mpmath.libmp import NoConvergence as BackendNoConvergence
assert NoConvergence is BackendNoConvergence
assert s.mathml(x) == '<ci>x</ci>'
"""
    subprocess.run([sys.executable, "-I", "-c", code], check=True, timeout=30)
