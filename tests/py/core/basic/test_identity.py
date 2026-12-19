"""Object identity: a node comes back as its live Python object."""

import gc
import pickle

from sympy_bela.sympy import Basic, Dummy, Float, Symbol, Tuple, sin, symbols
from sympy_bela.sympy.algebras import Quaternion


def test_same_node_same_object():
    x = Symbol("x")
    assert Symbol("x") is x
    assert sin(x) is sin(x)
    assert (x + 1).args[1] is x
    assert Tuple(x, 2)[0] is x
    assert pickle.loads(pickle.dumps(x)) is x
    assert Dummy("x") is not Dummy("x")


def test_is_same_preserves_the_classes_of_python_arguments():
    python_arg = Basic(1.0)
    symbolic_arg = Basic(Float(1))
    assert Basic.is_same(python_arg, Basic(1.0))
    assert not Basic.is_same(python_arg, symbolic_arg)
    assert not Basic.is_same(symbolic_arg, python_arg)


def test_quaternion_attributes_live_with_the_node():
    q = Quaternion(1, 2, 3, 4, real_field=False)
    p = Quaternion(1, 2, 3, 4)
    assert q is not p
    assert q.real_field is False and p.real_field is True
    w, x, y, z = symbols("w x y z")
    t = Tuple(Quaternion(w, x, y, z, norm=7))
    gc.collect()
    assert t[0].norm() == 7
    assert Quaternion(w, x, y, z).subs(w, 1).norm() != 7


def test_args_cycle_is_collected():
    import weakref

    class Holder(Basic):
        pass

    child = Holder(Symbol("x_args_cycle"))
    parent = Holder(child, Symbol("y_args_cycle"))
    assert parent.args[0] is child
    child.parent = parent  # child -> parent -> args tuple -> child
    ref = weakref.ref(parent)
    del parent, child
    gc.collect()
    assert ref() is None
