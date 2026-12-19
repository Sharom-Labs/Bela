"""A user `Basic` subclass that nothing uses any more is freed by the
garbage collector, as in SymPy, even after it made instances."""

import gc
import weakref

from sympy_bela.sympy import Basic, Symbol


def test_unused_user_class_is_collected():
    refs = []
    for _ in range(5):

        class Plain(Basic):
            pass

        Plain(Symbol("x"))
        refs.append(weakref.ref(Plain))
    del Plain
    gc.collect()
    assert [r() for r in refs] == [None] * 5


def test_user_class_with_live_instance_survives():
    class Kept(Basic):
        pass

    obj = Kept(Symbol("y"))
    ref = weakref.ref(Kept)
    del Kept
    gc.collect()
    assert ref() is not None
    assert type(obj) is ref()
    assert obj.args == (Symbol("y"),)
