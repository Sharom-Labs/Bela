"""A Symbol subclass whose instances carry attributes (MatchPy's wildcards):
``Symbol.__xnew__`` makes a fresh object each time, which keeps its own
attributes inside expressions and through copies; ``__getstate__`` travels
through pickling; and ``_args`` is the raw args tuple, as in SymPy. Two
such instances with equal ``_hashable_content`` are equal (``a + b`` is
``2*a``)."""

import copy
import pickle

import sympy
import sympy_bela.sympy as sympy_bela


def _classes(m):
    class Tagged(m.Symbol):
        def __new__(cls, name, tag=None):
            obj = m.Symbol.__xnew__(cls, name)
            obj.tag = tag
            return obj

        def __getnewargs__(self):
            return (self.name,)

        def __getstate__(self):
            return {"tag": self.tag}

        def __copy__(self):
            return type(self)(self.name, self.tag)

    return Tagged


# Pickle needs module-level classes.
SympyTagged = _classes(sympy)
belaTagged = _classes(sympy_bela)
SympyTagged.__qualname__ = "SympyTagged"
belaTagged.__qualname__ = "belaTagged"


def _behavior(m, Tagged):
    x = m.Symbol("x")
    a, b = Tagged("a", 1), Tagged("a", 2)
    c = copy.copy(a)
    c.tag = 3
    e = m.Mul(x, c, evaluate=False)
    back = pickle.loads(pickle.dumps(a))
    return [
        a is b,
        (a == b, hash(a) == hash(b), str(a + b), str(x + a + b)),
        [getattr(t, "tag", None) for t in (a + b).args],
        (a.tag, b.tag, c.tag),
        [getattr(t, "tag", None) for t in e.args if t != x],
        (back.tag, back.name, type(back).__name__),
        (x + 1)._args == (x + 1).args,
        m.Integral(x, (x, 0, 1))._args == m.Integral(x, (x, 0, 1)).args,
    ]


def test_symbol_subclass_state_as_sympy():
    assert _behavior(sympy_bela, belaTagged) == _behavior(sympy, SympyTagged)


def test_lazy_symbol_survives_its_list_being_cleared_during_conversion():
    """Converting a list may build a lazily made symbol, which runs the
    subclass's ``_hashable_content``; if that empties the list, the item
    must stay alive until the conversion is done."""
    holder = []

    class Clearing(sympy_bela.Symbol):
        def _hashable_content(self):
            holder.clear()
            return super()._hashable_content()

    holder.append(sympy_bela.Symbol.__xnew__(Clearing, "s"))
    result = sympy_bela.flatten(holder)
    assert [str(item) for item in result] == ["s"]
