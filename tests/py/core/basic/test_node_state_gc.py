"""Attributes of user objects kept with their node, and the collector.

A node keeps the attributes of its objects (as a SymPy container keeps the
object), and cycles through those attributes are still collected. The
expected values are SymPy 1.14's (checked against it), on every CPython:
3.13 and 3.14.0's collector empties a dict materialized from an object's
inline values when it collects the object (see
tests/fixtures/cpython_gc_inline_dict_repro.py).
"""

import gc
import weakref

from sympy_bela.sympy import Basic, Expr, Symbol, Tuple
from sympy_bela.sympy.core.cache import clear_cache


class Holder(Basic):
    pass


class Term(Expr):
    pass


class Payload:
    pass


def test_attributes_survive_a_collected_cycle():
    # The object is only held through its own attributes; its node through
    # the tuple. The attributes stay intact after a collection.
    h = Holder(Symbol("x_survive"))
    h.items = [1, 2, 3]
    h.self = h
    t = Tuple(h)
    del h
    gc.collect()
    assert t[0].items == [1, 2, 3]
    assert t[0].self is t[0]


def test_equal_node_gets_intact_attributes():
    t = Tuple(Holder(Symbol("x_equal_node")))
    h = t[0]
    h.items = [1]
    h.self = h
    del h
    for _ in range(3):
        gc.collect()
    Holder(Symbol("x_equal_node"))  # a new object of the node
    assert t[0].items == [1]
    assert t[0].self is t[0]


def test_attributes_set_in_new_are_kept_with_the_node():
    class Tagged(Basic):
        def __new__(cls, *args):
            obj = Basic.__new__(cls, *args)
            obj.tag = [str(args[0])]
            return obj

    t = Tuple(Tagged(Symbol("x_tagged")))
    gc.collect()
    assert t[0].tag == ["x_tagged"]


def test_cycle_through_parent_attribute_is_collected():
    child = Holder(Symbol("x_parent_cycle"))
    parent = Holder(child, Symbol("y_parent_cycle"))
    child.parent = parent  # child -> parent -> (node) child
    ref = weakref.ref(parent)
    # The child's object goes first; its node and attributes stay with the
    # parent's node.
    del child
    gc.collect()
    assert ref() is not None
    assert ref().args[0].parent is ref()
    del parent
    gc.collect()
    assert ref() is None


def test_self_cycle_is_collected():
    h = Holder(Symbol("x_self_cycle"))
    payload = Holder(Symbol("x_payload"))
    h.self = h
    h.payload = payload
    ref = weakref.ref(payload)
    del h, payload
    gc.collect()
    assert ref() is None


def test_cycle_through_engine_expression_is_collected():
    x = Symbol("x_engine_cycle")
    m = Term(x)
    e = x + m
    m.expr = e  # m -> e -> (node) m
    m.payload = Payload()
    ref = weakref.ref(m.payload)
    del m, e
    clear_cache()  # SymPy's cache holds the sum
    gc.collect()
    assert ref() is None


def test_attributes_of_a_node_in_an_expression():
    x = Symbol("x_in_expr")
    m = Term(x)
    m.data = {"k": 1}
    e = 2 * x + m
    del m
    gc.collect()
    (t,) = [a for a in e.args if isinstance(a, Term)]
    assert t.data == {"k": 1}


def test_each_construction_has_its_own_attributes_and_is_collected():
    # Each construction makes an object of its own (as SymPy's uncached
    # Basic.__new__); the one a container holds keeps its attributes, the
    # others go with their cycles.
    x = Symbol("x_own_objects")
    h1 = Holder(x)
    h1.self, h1.payload = h1, Payload()
    h2 = Holder(x)
    h2.self, h2.payload = h2, Payload()
    assert h1 is not h2 and h1.payload is not h2.payload
    r1, r2 = weakref.ref(h1.payload), weakref.ref(h2.payload)
    t = Tuple(h1)
    del h1, h2
    gc.collect()
    assert r2() is None
    assert t[0].payload is r1()
    assert t[0].self is t[0]
    del t
    gc.collect()
    assert r1() is None
